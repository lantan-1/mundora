use vsm_gpu::*;

const ID: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];
const FRONT: [f32; 3] = [0.0, 0.0, -1.0];
const BACK: [f32; 3] = [0.0, 0.0, 1.0];
const LIGHT: ShadowMap = ShadowMap {
    world_to_clip: ID,
    to_light: FRONT,
    bias: 0.0,
};

fn p(map: u32, x: u32, y: u32) -> Page {
    Page { map, x, y }
}

fn draw(cache: &mut Cache, pages: &[Page]) {
    let d = cache.process(pages.iter().copied());
    assert!(d.failed.is_empty());
    for job in &d.to_render {
        cache.mark_rendered(job);
    }
}

// Project exactly onto a subrectangle of the 128 x 128 page grid.
fn bounds(x0: f32, y0: f32, x1: f32, y1: f32) -> Aabb {
    Aabb {
        min: [x0 / 64.0 - 1.0, 1.0 - y1 / 64.0, 0.25],
        max: [x1 / 64.0 - 1.0, 1.0 - y0 / 64.0, 0.75],
    }
}

#[test]
fn global_lru_uses_map_id_and_last_hit() {
    let mut cache = Cache::new(3, 2, 2);
    let [a, b, c] = [p(0, 7, 9), p(1, 7, 9), p(2, 7, 9)];
    draw(&mut cache, &[a, b]);
    cache.begin_frame();
    assert_eq!(cache.process([a]).reusable, [a]);
    cache.begin_frame();
    let d = cache.process([c]);
    assert_eq!(d.to_render, [Render { page: c, slot: 1, evicted: Some(b) }]);
    assert_eq!(cache.table()[a.index()], VALID);
    assert_eq!(cache.table()[b.index()], 0);
    assert_eq!(cache.table()[c.index()], VALID | DIRTY | 1);
    cache.begin_frame();
    assert_eq!(cache.process([b]).to_render[0].evicted, Some(a));
}

#[test]
fn protect_hits_even_when_misses_come_first() {
    let mut cache = Cache::new(2, 2, 1);
    let [a, b, c] = [p(0, 0, 0), p(1, 1, 1), p(1, 2, 2)];
    draw(&mut cache, &[a, b]);
    cache.begin_frame();
    let d = cache.process([c, a, c, a]);
    assert_eq!(d.reusable, [a]);
    assert_eq!(d.to_render.len(), 1);
    assert_eq!(d.to_render[0].evicted, Some(b));
    assert_eq!(cache.process([b, b]).failed, [b]);
    cache.begin_frame();
    assert_eq!(cache.process([b]).to_render[0].evicted, Some(c));
}

#[test]
fn unfinished_pages_stay_dirty_across_frames() {
    let mut cache = Cache::new(1, 1, 1);
    let page = p(0, 0, 0);
    let first = cache.process([page]);
    cache.begin_frame();
    let retry = cache.process([page]);
    assert_eq!(retry.to_render, first.to_render);
    cache.mark_rendered(&retry.to_render[0]);
    cache.begin_frame();
    assert_eq!(cache.process([page]).reusable, [page]);
}

#[test]
fn shader_layout_and_bitmap_extremes() {
    assert_eq!(std::mem::size_of::<ShadowMap>(), 80);
    assert_eq!(std::mem::offset_of!(ShadowMap, bias), 76);
    for (name, value) in [
        ("GRID", GRID.to_string()),
        ("PAGE_SIZE", PAGE_SIZE.to_string()),
        ("VALID", format!("{VALID:#x}")),
        ("DIRTY", format!("{DIRTY:#x}")),
        ("SLOT_MASK", format!("{SLOT_MASK:#x}")),
    ] {
        assert!(WGSL.contains(&format!("const {name} = {value}u;")));
    }
    let mut words = [0; 1024];
    words[0] = 0x8000_0001;
    words[1] = 1;
    words[1023] = 1 << 31;
    assert_eq!(requested_pages(&words).collect::<Vec<_>>(),
        [p(0, 0, 0), p(0, 31, 0), p(0, 32, 0), p(1, 127, 127)]);
}

fn two_map_fixture() -> (GBuffer<'static>, [ShadowMap; 2]) {
    let g = GBuffer {
        size: [4, 2],
        depth: &[0.25, 1.0, 0.0, 0.75, 0.5, 0.5, 0.5, -0.1],
        normals: &[FRONT, FRONT, BACK, FRONT, BACK, FRONT, [0.0; 3], FRONT],
        clip_to_world: ID,
    };
    let mut other = LIGHT;
    other.to_light = BACK;
    other.world_to_clip[3][0] = 0.5; // 32 pages right
    other.bias = 0.125;
    (g, [LIGHT, other])
}

#[test]
fn hand_computed_two_map_gbuffer() {
    let (g, maps) = two_map_fixture();
    let bits = mark_pages(&g, &maps);
    // Pixel centers are at x=16,48,80,112 and y=32,96 in page units.
    let mut expected = vec![0; 1024];
    for word in [128, 131, 385, 512 + 131, 512 + 385] {
        expected[word] = 1 << 16;
    }
    assert_eq!(bits, expected);
    assert_eq!(requested_pages(&bits).collect::<Vec<_>>(), [
        p(0, 16, 32), p(0, 112, 32), p(0, 48, 96), p(1, 112, 32), p(1, 48, 96),
    ]);
}

#[test]
fn samples_match_swiftshader_readback() {
    let (g, maps) = two_map_fixture();
    let mut cache = Cache::new(2, 5, 2);
    let d = cache.process(requested_pages(&mark_pages(&g, &maps)));
    for job in &d.to_render[..4] {
        cache.mark_rendered(job);
    }
    let mut atlas = vec![1.0; 256 * 384];
    atlas[0] = 0.0;
    atlas[128 * 256 + 128] = 0.5;
    let probes = [
        (0, [-0.75, 0.5, 0.25], FRONT),
        (0, [0.75, 0.5, 0.75], FRONT),
        (1, [0.25, 0.5, 0.75], BACK),
        (1, [0.25, 0.5, 0.625], BACK),
        (1, [-0.75, -0.5, 0.75], BACK),
        (1, [0.0, 0.0, 0.5], BACK),
        (1, [0.25, 0.5, 0.75], FRONT),
        (1, [1.0, 0.5, 0.75], BACK),
        (1, [0.2502, 0.5, 0.75], BACK),
        (2, [0.0, 0.0, 0.75], BACK),
    ];
    let values = probes.map(|(id, pos, n)| sample_shadow(&cache, &atlas, &maps, id, pos, n));
    assert_eq!(values, [0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
}

#[test]
fn reconstruct_and_divide_by_both_homogeneous_coordinates() {
    let mut g = GBuffer {
        size: [1, 1], depth: &[0.5], normals: &[FRONT], clip_to_world: ID,
    };
    g.clip_to_world[2][0] = 2.0;
    g.clip_to_world[3][3] = 2.0; // world = (0.5, 0, 0.25)
    let mut light = LIGHT;
    light.world_to_clip[3][3] = 2.0;
    assert_eq!(requested_pages(&mark_pages(&g, &[light])).collect::<Vec<_>>(), [p(0, 80, 64)]);
    for w in [0.0, -1.0] {
        g.clip_to_world[3][3] = w;
        assert!(mark_pages(&g, &[light]).iter().all(|&v| v == 0));
    }
}

#[test]
fn bitmap_merges_duplicate_pixels_and_word_neighbors() {
    let mut light = LIGHT;
    light.world_to_clip[0][0] = 1.0 / 32.0;
    light.world_to_clip[3][0] = 2.0 / 64.0;
    let g = GBuffer {
        size: [8, 1], depth: &[0.25; 8], normals: &[FRONT; 8], clip_to_world: ID,
    };
    let bits = mark_pages(&g, &[light]);
    assert_eq!(bits[64 * 4 + 2], 0b1111);
    assert_eq!(requested_pages(&bits).count(), 4);
}

#[test]
fn clip_edges_are_half_open_in_uv_and_closed_in_light_depth() {
    let g = GBuffer {
        size: [1, 1], depth: &[0.0], normals: &[FRONT], clip_to_world: ID,
    };
    for (translation, expected) in [
        ([-1.0, 1.0, 1.0, 1.0], Some(p(0, 0, 0))),
        ([1.0, 0.0, 0.5, 1.0], None),
        ([0.0, -1.0, 0.5, 1.0], None),
        ([0.0, 0.0, 1.1, 1.0], None),
        ([0.0, 0.0, -0.1, 1.0], None),
        ([0.0, 0.0, 0.5, -1.0], None),
    ] {
        let mut light = LIGHT;
        light.world_to_clip[3] = translation;
        let bits = mark_pages(&g, &[light]);
        assert_eq!(requested_pages(&bits).next(), expected);
    }
}

#[test]
fn sample_uses_nonzero_slot_row_column_and_local_texel() {
    let mut cache = Cache::new(2, 5, 2);
    assert_eq!(cache.atlas_size(), [256, 384]);
    let page = p(1, 64, 64);
    let jobs = cache.process([p(0, 64, 64), p(0, 0, 1), p(0, 0, 2), page]);
    let mut atlas = vec![1.0; 256 * 384];
    atlas[(128 + 127) * 256 + 128 + 3] = 0.5;
    let mut maps = [LIGHT; 2];
    maps[1].bias = 0.125;
    let world = [3.5 / 8192.0, -127.5 / 8192.0, 0.75];
    let sample = |cache: &Cache, id, pos| sample_shadow(cache, &atlas, &maps, id, pos, FRONT);
    assert_eq!(sample(&cache, 1, world), 1.0); // dirty
    for job in &jobs.to_render {
        cache.mark_rendered(job);
    }
    assert_eq!(sample(&cache, 1, world), 0.0);
    assert_eq!(sample(&cache, 0, world), 1.0);
    assert_eq!(sample(&cache, 1, [world[0], world[1], 0.625]), 1.0);
    assert_eq!(sample(&cache, 1, [world[0], -128.5 / 8192.0, 0.75]), 1.0);
    assert_eq!(sample_shadow(&cache, &atlas, &maps, 1, world, BACK), 1.0);
    cache.invalidate(1, &maps[1], bounds(64.0, 64.0, 64.9, 64.9));
    assert_eq!(sample(&cache, 1, world), 1.0);
}

#[test]
fn evicted_unmapped_and_outside_do_not_read_stale_depth() {
    let mut cache = Cache::new(2, 1, 1);
    let atlas = vec![0.0; 128 * 128];
    let sample = |cache: &Cache, map, x| {
        sample_shadow(cache, &atlas, &[LIGHT; 2], map, [x, 0.0, 0.75], FRONT)
    };
    draw(&mut cache, &[p(0, 64, 64)]);
    assert_eq!(sample(&cache, 0, 0.0), 0.0);
    assert_eq!(sample(&cache, 1, 0.0), 1.0);
    cache.begin_frame();
    draw(&mut cache, &[p(1, 64, 64)]);
    assert_eq!(sample(&cache, 0, 0.0), 1.0);
    assert_eq!(sample(&cache, 1, 0.0), 0.0);
    assert_eq!(sample(&cache, 1, 1.0), 1.0);
    assert_eq!(sample(&cache, 2, 0.0), 1.0);
}

#[test]
fn projected_box_clips_to_map_and_dirties_residents_once() {
    let mut cache = Cache::new(1, 5, 3);
    let pages = [p(0, 0, 0), p(0, 1, 0), p(0, 1, 1), p(0, 2, 0), p(0, 0, 2)];
    draw(&mut cache, &pages);
    let area = bounds(-2.0, -3.0, 1.25, 1.5);
    assert_eq!(cache.invalidate(0, &LIGHT, area), 3);
    assert_eq!(cache.invalidate(0, &LIGHT, area), 0);
    assert_eq!(cache.table()[p(0, 0, 1).index()], 0);
    let d = cache.process(pages);
    assert_eq!(d.reusable, pages[3..]);
    for (slot, job) in d.to_render.iter().enumerate() {
        assert_eq!(job.page, pages[slot]);
        assert_eq!(job.slot, slot as u32);
        assert_eq!(job.evicted, None);
    }
}

#[test]
fn rotated_projection_needs_mixed_corners() {
    let mut light = LIGHT;
    light.world_to_clip[0][0] = 0.5;
    light.world_to_clip[1][0] = -0.5;
    light.world_to_clip[0][1] = 0.5;
    light.world_to_clip[1][1] = 0.5;
    let mut cache = Cache::new(1, 2, 1);
    draw(&mut cache, &[p(0, 62, 64), p(0, 65, 64)]);
    let area = bounds(62.5, 62.5, 65.5, 65.5);
    assert_eq!(cache.invalidate(0, &light, area), 2);
}

#[test]
fn crossing_projection_plane_is_conservative_but_outside_boxes_are_skipped() {
    let mut cache = Cache::new(1, 2, 2);
    draw(&mut cache, &[p(0, 0, 0), p(0, 127, 127)]);
    let area = bounds(20.0, 20.0, 21.0, 21.0);
    assert_eq!(cache.invalidate(0, &LIGHT, bounds(128.0, 127.0, 129.0, 128.0)), 0);
    let mut light = LIGHT;
    light.world_to_clip[2][3] = 1.0;
    light.world_to_clip[3][3] = -1.0;
    assert_eq!(cache.invalidate(0, &light, area), 0);
    light.world_to_clip[3][3] = -0.5;
    assert_eq!(cache.invalidate(0, &light, area), 2);
}

#[test]
fn static_reuse_then_motion_only_redraws_old_and_new_footprints_per_map() {
    let mut maps = [LIGHT; 2];
    maps[1].world_to_clip[3][1] = -0.25;
    let g = GBuffer {
        size: [4, 1], depth: &[0.75; 4], normals: &[FRONT; 4], clip_to_world: ID,
    };
    let mut cache = Cache::new(2, 8, 4);
    let bits = mark_pages(&g, &maps);
    let pages = requested_pages(&bits).collect::<Vec<_>>();
    assert_eq!(pages.len(), 8);
    draw(&mut cache, &pages);
    let clean = cache.table().to_vec();
    let old = bounds(16.0, 64.0, 16.5, 64.5);
    let new = bounds(112.0, 64.0, 112.5, 64.5);
    cache.begin_frame();
    assert_eq!(cache.moved(&maps, old, old), 0);
    let d = cache.process(requested_pages(&bits));
    assert!(d.to_render.is_empty());
    assert_eq!(d.reusable, pages);
    cache.begin_frame();
    assert_eq!(cache.moved(&maps, old, new), 4);
    let d = cache.process(requested_pages(&bits));
    assert_eq!(d.reusable, [p(0, 48, 64), p(0, 80, 64), p(1, 48, 80), p(1, 80, 80)]);
    assert_eq!(d.to_render.len(), 4);
    for job in &d.to_render {
        assert!(job.evicted.is_none());
        cache.mark_rendered(job);
    }
    assert_eq!(cache.table(), clean);
    cache.begin_frame();
    assert_eq!(cache.process(requested_pages(&bits)).reusable, pages);
}
