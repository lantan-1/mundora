use crate::{Cache, Page, DIRTY, GRID, PAGES_PER_MAP, PAGE_SIZE, SLOT_MASK, VALID};

/// Column-major, matching WGSL mat4x4<f32>.
pub type Mat4 = [[f32; 4]; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// One 80-byte WGSL storage record. Direction is from surface to light.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug)]
pub struct ShadowMap {
    pub world_to_clip: Mat4,
    pub to_light: [f32; 3],
    pub bias: f32,
}

/// Row-major, top-left origin. Depth 1 is the clear value.
pub struct GBuffer<'a> {
    pub size: [u32; 2],
    pub depth: &'a [f32],
    pub normals: &'a [[f32; 3]],
    pub clip_to_world: Mat4,
}

fn transform(m: &Mat4, [x, y, z]: [f32; 3]) -> [f32; 4] {
    std::array::from_fn(|i| m[0][i] * x + m[1][i] * y + m[2][i] * z + m[3][i])
}

fn uv([x, y, _, w]: [f32; 4]) -> [f32; 2] {
    [x / w * 0.5 + 0.5, 0.5 - y / w * 0.5]
}

fn page_for_texel(map: u32, [x, y]: [u32; 2]) -> Page {
    Page {
        map,
        x: x / PAGE_SIZE,
        y: y / PAGE_SIZE,
    }
}

impl ShadowMap {
    fn project(&self, world: [f32; 3], normal: [f32; 3]) -> Option<([u32; 2], f32)> {
        let facing: f32 = normal
            .into_iter()
            .zip(self.to_light)
            .map(|(n, l)| n * l)
            .sum();
        let clip = transform(&self.world_to_clip, world);
        if facing <= 0.0 || clip[3] <= 0.0 {
            return None;
        }
        let st = uv(clip);
        let z = clip[2] / clip[3];
        if !st.iter().all(|v| (0.0..1.0).contains(v)) || !(0.0..=1.0).contains(&z) {
            return None;
        }
        Some((st.map(|v| (v * (GRID * PAGE_SIZE) as f32) as u32), z))
    }

    /// Inclusive page range of the projected box. With positive w, extrema
    /// of each projected coordinate occur at corners. Crossing w=0 can
    /// produce unbounded coordinates, so conservatively cover the map.
    pub fn page_bounds(&self, bounds: Aabb) -> Option<([u32; 2], [u32; 2])> {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        let mut visible_corners = 0;
        for mask in 0..8 {
            let corner = std::array::from_fn(|i| {
                assert!(bounds.min[i] <= bounds.max[i]);
                if mask & (1 << i) == 0 {
                    bounds.min[i]
                } else {
                    bounds.max[i]
                }
            });
            let clip = transform(&self.world_to_clip, corner);
            if clip[3] <= 0.0 {
                continue;
            }
            visible_corners += 1;
            let [u, v] = uv(clip);
            for (i, value) in [u, v, clip[2] / clip[3]].into_iter().enumerate() {
                lo[i] = lo[i].min(value);
                hi[i] = hi[i].max(value);
            }
        }
        match visible_corners {
            0 => return None,
            8 => (),
            _ => return Some(([0; 2], [GRID - 1; 2])),
        }
        if hi.iter().any(|&v| v < 0.0) || lo[0] >= 1.0 || lo[1] >= 1.0 || lo[2] > 1.0 {
            return None;
        }
        let page = |v: f32| ((v.clamp(0.0, 1.0) * GRID as f32) as u32).min(GRID - 1);
        Some(([page(lo[0]), page(lo[1])], [page(hi[0]), page(hi[1])]))
    }
}

/// CPU equivalent of a cleared bitmap followed by one mark_pages dispatch.
pub fn mark_pages(g: &GBuffer<'_>, maps: &[ShadowMap]) -> Vec<u32> {
    let [width, height] = g.size;
    assert_eq!(g.depth.len(), (width as usize).checked_mul(height as usize).unwrap());
    assert_eq!(g.normals.len(), g.depth.len());
    assert!(maps.len() <= (u32::MAX / PAGES_PER_MAP) as usize);
    let mut bits = vec![0; maps.len() * (PAGES_PER_MAP / 32) as usize];
    for (i, &z) in g.depth.iter().enumerate() {
        if !(0.0..1.0).contains(&z) {
            continue;
        }
        let x = (i % width as usize) as f32;
        let y = (i / width as usize) as f32;
        let ndc = [
            (x + 0.5) / width as f32 * 2.0 - 1.0,
            1.0 - (y + 0.5) / height as f32 * 2.0,
            z,
        ];
        let [x, y, z, w] = transform(&g.clip_to_world, ndc);
        if w <= 0.0 {
            continue;
        }
        let world = [x / w, y / w, z / w];
        for (map, light) in maps.iter().enumerate() {
            if let Some((texel, _)) = light.project(world, g.normals[i]) {
                let index = page_for_texel(map as u32, texel).index();
                bits[index / 32] |= 1 << (index % 32);
            }
        }
    }
    bits
}

/// Hard shadow visibility. Dirty, missing and out-of-map samples are lit.
/// The atlas contains one depth per texel in row-major order.
pub fn sample_shadow(
    cache: &Cache,
    atlas: &[f32],
    maps: &[ShadowMap],
    map: u32,
    world: [f32; 3],
    normal: [f32; 3],
) -> f32 {
    let [width, height] = cache.atlas_size();
    assert_eq!(atlas.len(), (width as usize).checked_mul(height as usize).unwrap());
    assert_eq!(maps.len(), cache.table().len() / PAGES_PER_MAP as usize);
    let Some(light) = maps.get(map as usize) else {
        return 1.0;
    };
    let Some(([tx, ty], depth)) = light.project(world, normal) else {
        return 1.0;
    };
    let page = page_for_texel(map, [tx, ty]);
    let entry = cache.table()[page.index()];
    if entry & (VALID | DIRTY) != VALID {
        return 1.0;
    }
    let [x, y] = cache.origin(entry & SLOT_MASK);
    let i = (y + ty % PAGE_SIZE) as usize * width as usize + (x + tx % PAGE_SIZE) as usize;
    if depth - light.bias <= atlas[i] {
        1.0
    } else {
        0.0
    }
}
