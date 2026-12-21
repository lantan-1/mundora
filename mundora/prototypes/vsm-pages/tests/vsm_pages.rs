//! VSM 页表原型测试：分配/回收、LRU 淘汰、帧钉住、脏标记、
//! 地址换算往返、mip 坐标换算、clipmap 原点对齐。

use vsm_pages::{
    AtlasLayout, Clipmap, ClipmapConfig, DemandReason, PageEntry, PageRect, PhysicalPageId,
    SnapMode, TexelRect, Vec3, VirtualPageCoord, VirtualTexelCoord, VsmCache, VsmConfig, VsmError,
};

fn page(mip: u8, x: u32, y: u32) -> VirtualPageCoord {
    VirtualPageCoord::new(mip, x, y)
}

fn cache_with_pool(pool: usize) -> VsmCache {
    VsmCache::new(VsmConfig {
        physical_page_count: pool,
        mip_levels: 8,
        atlas_pages_per_row: None,
    })
    .unwrap()
}

// ---------------------------------------------------------------- 地址空间

#[test]
fn mip_geometry_halves_each_level() {
    let pages: Vec<u32> = (0..8)
        .map(|mip| VirtualPageCoord::pages_per_axis(mip).unwrap())
        .collect();
    assert_eq!(pages, vec![128, 64, 32, 16, 8, 4, 2, 1]);
    let texels: Vec<u32> = (0..8)
        .map(|mip| VirtualPageCoord::texels_per_axis(mip).unwrap())
        .collect();
    assert_eq!(texels, vec![16384, 8192, 4096, 2048, 1024, 512, 256, 128]);
    assert_eq!(VirtualPageCoord::pages_per_axis(8), None);
    // 至少 4 级 mip 的总页数（任务要求）。
    assert!(pages[..4].iter().sum::<u32>() > 0);
}

#[test]
fn parent_children_and_mip_conversion() {
    let p = page(0, 37, 91);
    assert_eq!(p.parent(), Some(page(1, 18, 45)));
    assert_eq!(p.to_mip(2), Some(page(2, 9, 22)));
    assert_eq!(page(2, 9, 22).to_mip(0), Some(page(0, 36, 88)));

    let parent = page(3, 5, 9);
    let children = parent.children().unwrap();
    assert_eq!(
        children,
        [page(2, 10, 18), page(2, 11, 18), page(2, 10, 19), page(2, 11, 19)]
    );
    for child in children {
        assert_eq!(child.parent(), Some(parent));
    }
    assert_eq!(page(0, 0, 0).children(), None);
    assert_eq!(page(7, 0, 0).parent(), None);
}

#[test]
fn texel_to_page_boundaries() {
    assert_eq!(
        VirtualPageCoord::from_virtual_texel(0, 0, 0),
        Some(page(0, 0, 0))
    );
    assert_eq!(
        VirtualPageCoord::from_virtual_texel(0, 127, 128),
        Some(page(0, 0, 1))
    );
    assert_eq!(
        VirtualPageCoord::from_virtual_texel(0, 16383, 16383),
        Some(page(0, 127, 127))
    );
    assert_eq!(VirtualPageCoord::from_virtual_texel(0, 16384, 0), None);
    assert_eq!(
        VirtualPageCoord::from_virtual_texel(1, 8191, 8191),
        Some(page(1, 63, 63))
    );
    let texel = VirtualTexelCoord::new(0, 130, 255);
    assert_eq!(texel.page(), Some(page(0, 1, 1)));
    assert_eq!(texel.offset_in_page(), (2, 127));
    assert!(page(0, 1, 1).contains_texel(130, 255));
    assert!(!page(0, 1, 1).contains_texel(256, 255));
}

#[test]
fn page_entry_u32_encoding_roundtrip() {
    let entry = PageEntry::mapped(PhysicalPageId(12345), true);
    let bits = entry.encode_u32();
    assert_ne!(bits & (1 << 31), 0, "valid bit");
    assert_ne!(bits & (1 << 30), 0, "dirty bit");
    assert_eq!(PageEntry::decode_u32(bits), entry);

    let clean = PageEntry::mapped(PhysicalPageId(0), false);
    assert_eq!(PageEntry::decode_u32(clean.encode_u32()), clean);
    assert_eq!(
        PageEntry::decode_u32(PageEntry::INVALID.encode_u32()),
        PageEntry::INVALID
    );
}

#[test]
fn atlas_layout_square_and_partial() {
    let layout = AtlasLayout::new(1024, None);
    assert_eq!(layout.pages_per_row, 32);
    assert_eq!(layout.pages_per_column, 32);
    assert_eq!(layout.atlas_texel_size(), (4096, 4096));
    assert_eq!(layout.page_origin_texel(PhysicalPageId(0)), Some((0, 0)));
    assert_eq!(
        layout.page_origin_texel(PhysicalPageId(33)),
        Some((128, 128))
    );
    assert_eq!(layout.page_origin_texel(PhysicalPageId(1024)), None);

    // 池大小非完全平方：10 页排 4×3，尾部两个空格位。
    let layout = AtlasLayout::new(10, None);
    assert_eq!((layout.pages_per_row, layout.pages_per_column), (4, 3));
    assert_eq!(
        layout.page_origin_texel(PhysicalPageId(9)),
        Some((128, 256))
    );
    assert_eq!(
        layout.atlas_texel_to_page(130, 260),
        Some((PhysicalPageId(9), 2, 4))
    );
    assert_eq!(layout.atlas_texel_to_page(384, 256), None, "empty slot");
    assert_eq!(layout.atlas_texel_to_page(9999, 0), None, "outside atlas");
}

// ---------------------------------------------------------------- 分配/回收

#[test]
fn allocate_distinct_pages_and_recycle() {
    let mut cache = cache_with_pool(4);
    cache.begin_frame(1).unwrap();
    let (a, b) = (page(0, 0, 0), page(0, 1, 0));
    let demand = cache.process_demand(&[a, b]).unwrap();
    assert_eq!(demand.to_render.len(), 2);
    assert_eq!(demand.to_render[0].physical_page, PhysicalPageId(0));
    assert_eq!(demand.to_render[1].physical_page, PhysicalPageId(1));
    assert_eq!(cache.allocated_page_count(), 2);
    assert_eq!(cache.free_page_count(), 2);
    assert_eq!(cache.physical_page_owner(PhysicalPageId(0)), Some(a));

    // 回收后空闲页被复用（栈式空闲表：刚回收的页先被再分配）。
    assert!(cache.invalidate(a).unwrap());
    assert!(!cache.is_mapped(a));
    assert_eq!(cache.allocated_page_count(), 1);
    assert!(!cache.invalidate(a).unwrap(), "double invalidate is a no-op");

    let c = page(0, 2, 0);
    let demand = cache.process_demand(&[c]).unwrap();
    assert_eq!(demand.to_render[0].physical_page, PhysicalPageId(0));
    assert_eq!(cache.physical_page_owner(PhysicalPageId(0)), Some(c));

    cache.clear();
    assert_eq!(cache.allocated_page_count(), 0);
    assert_eq!(cache.free_page_count(), 4);
    assert_eq!(cache.dirty_page_count(), 0);
    assert!(cache.mapped_pages().is_empty());
}

#[test]
fn invalid_config_rejected() {
    for config in [
        VsmConfig {
            physical_page_count: 0,
            ..Default::default()
        },
        VsmConfig {
            mip_levels: 0,
            ..Default::default()
        },
        VsmConfig {
            mip_levels: 9,
            ..Default::default()
        },
        VsmConfig {
            atlas_pages_per_row: Some(0),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            VsmCache::new(config),
            Err(VsmError::InvalidConfig(_))
        ));
    }
}

#[test]
fn invalid_demand_is_atomic() {
    let mut cache = cache_with_pool(8);
    cache.begin_frame(1).unwrap();
    let good = page(0, 3, 3);
    let bad = page(0, 128, 0); // mip0 每轴只有 128 页，x=128 越界
    assert!(matches!(
        cache.process_demand(&[good, bad]),
        Err(VsmError::InvalidPageCoord { coord }) if coord == bad
    ));
    assert!(!cache.is_mapped(good), "no partial allocation on error");
    assert_eq!(cache.allocated_page_count(), 0);
}

#[test]
fn frame_ids_must_increase() {
    let mut cache = cache_with_pool(4);
    cache.begin_frame(0).unwrap();
    assert!(matches!(
        cache.begin_frame(0),
        Err(VsmError::NonMonotonicFrame { .. })
    ));
    cache.begin_frame(7).unwrap();
    assert!(cache.begin_frame(3).is_err());
    assert_eq!(cache.current_frame(), 7);
}

// ---------------------------------------------------------------- LRU 淘汰

#[test]
fn lru_eviction_order() {
    let mut cache = cache_with_pool(3);
    let (a, b, c, d, e) = (
        page(0, 0, 0),
        page(0, 1, 0),
        page(0, 2, 0),
        page(0, 3, 0),
        page(0, 4, 0),
    );
    cache.begin_frame(1).unwrap();
    cache.process_demand(&[a, b, c]).unwrap();
    cache.mark_rendered(&[a, b, c]).unwrap();

    // 第 2 帧只用 B，B 变为最近使用；此时 LRU 顺序 A < C < B。
    cache.begin_frame(2).unwrap();
    let demand = cache.process_demand(&[b]).unwrap();
    assert_eq!(demand.reusable.len(), 1);
    // 池已满，需求 D 应淘汰最久未用的 A，并复用其物理页。
    let demand = cache.process_demand(&[d]).unwrap();
    assert_eq!(demand.to_render.len(), 1);
    assert_eq!(demand.to_render[0].evicted, Some(a));
    assert_eq!(demand.to_render[0].physical_page, PhysicalPageId(0));
    assert!(!cache.is_mapped(a));
    assert!(cache.is_mapped(b) && cache.is_mapped(c) && cache.is_mapped(d));

    // 第 3 帧需求 E：顺序 C < B < D，应淘汰 C。
    cache.begin_frame(3).unwrap();
    let demand = cache.process_demand(&[e]).unwrap();
    assert_eq!(demand.to_render[0].evicted, Some(c));
    assert_eq!(cache.stats().evictions, 2);
}

#[test]
fn pinned_pages_are_not_evicted() {
    let mut cache = cache_with_pool(2);
    let (a, b, c) = (page(0, 0, 0), page(0, 1, 0), page(0, 2, 0));
    cache.begin_frame(1).unwrap();
    // 同帧需求 A、B 后两者都被钉住，C 无页可淘汰 → 失败而非挤掉 A/B。
    let demand = cache.process_demand(&[a, b, c]).unwrap();
    assert_eq!(demand.to_render.len(), 2);
    assert_eq!(demand.failed, vec![c]);
    assert!(cache.is_mapped(a) && cache.is_mapped(b));
    assert!(cache.is_pinned(a) && cache.is_pinned(b));
    assert_eq!(cache.stats().demand_failures, 1);
    assert!(matches!(
        cache.ensure_page(c),
        Err(VsmError::PoolExhaustedAllPinned { coord }) if coord == c
    ));

    // 下一帧钉住过期，C 淘汰 LRU 的 A。
    cache.begin_frame(2).unwrap();
    assert!(!cache.is_pinned(a));
    let demand = cache.process_demand(&[c]).unwrap();
    assert_eq!(demand.to_render[0].evicted, Some(a));
}

#[test]
fn manual_pin_and_unpin() {
    let mut cache = cache_with_pool(2);
    let (a, b, c) = (page(0, 0, 0), page(0, 1, 0), page(0, 2, 0));
    cache.begin_frame(1).unwrap();
    cache.process_demand(&[a, b]).unwrap();
    cache.mark_rendered(&[a, b]).unwrap();

    cache.begin_frame(2).unwrap();
    cache.process_demand(&[b]).unwrap(); // B 本帧钉住，A 未钉住
    assert!(cache.pin_page(a).unwrap());
    // A、B 都钉住，C 失败。
    assert_eq!(cache.process_demand(&[c]).unwrap().failed, vec![c]);
    // 解钉 A 后 C 可淘汰 A（A 比 B 更久未用）。
    assert!(cache.unpin_page(a).unwrap());
    let demand = cache.process_demand(&[c]).unwrap();
    assert_eq!(demand.to_render[0].evicted, Some(a));
    // 未映射页钉住返回 false。
    assert!(!cache.pin_page(page(0, 9, 9)).unwrap());
}

#[test]
fn evicting_dirty_page_keeps_dirty_count_consistent() {
    let mut cache = cache_with_pool(1);
    let (a, b) = (page(0, 0, 0), page(0, 1, 0));
    cache.begin_frame(1).unwrap();
    cache.process_demand(&[a]).unwrap();
    assert_eq!(cache.dirty_page_count(), 1);
    cache.begin_frame(2).unwrap();
    cache.process_demand(&[b]).unwrap(); // 淘汰脏页 A，B 出生即脏
    assert_eq!(cache.dirty_page_count(), 1);
    assert_eq!(cache.mark_rendered(&[b]).unwrap(), 1);
    assert_eq!(cache.dirty_page_count(), 0);
}

// ---------------------------------------------------------------- 需求/脏标记

#[test]
fn demand_classification_and_dirty_flow() {
    let mut cache = cache_with_pool(8);
    let (a, b, c) = (page(0, 10, 10), page(0, 11, 10), page(0, 12, 10));

    cache.begin_frame(1).unwrap();
    // 重复需求去重；首次需求全部待渲染（新分配）。
    let demand = cache.process_demand(&[a, a, b]).unwrap();
    assert_eq!(demand.to_render.len(), 2);
    assert!(demand
        .to_render
        .iter()
        .all(|i| i.reason == DemandReason::NewlyAllocated));
    assert!(demand.reusable.is_empty());
    let phys_a = demand.to_render[0].physical_page;
    assert_eq!(cache.mark_rendered(&[a, b]).unwrap(), 2);
    assert_eq!(cache.mark_rendered(&[a, b]).unwrap(), 0, "already clean");

    // 第 2 帧：A、B 复用，C 新分配。
    cache.begin_frame(2).unwrap();
    let demand = cache.process_demand(&[a, b, c]).unwrap();
    assert_eq!(demand.reusable.len(), 2);
    assert_eq!(demand.to_render.len(), 1);
    assert_eq!(demand.to_render[0].coord, c);
    cache.mark_rendered(&[c]).unwrap();

    // 动态物体移动：A 标脏（重复标脏不重复计数）。
    assert!(cache.mark_dirty(a).unwrap());
    assert!(!cache.mark_dirty(a).unwrap());
    assert!(!cache.mark_dirty(page(0, 99, 99)).unwrap(), "unmapped");

    // 第 3 帧：A 因脏进入待渲染（物理页不变），B 复用。
    cache.begin_frame(3).unwrap();
    let demand = cache.process_demand(&[a, b]).unwrap();
    assert_eq!(demand.to_render.len(), 1);
    assert_eq!(demand.to_render[0].coord, a);
    assert_eq!(demand.to_render[0].reason, DemandReason::Dirty);
    assert_eq!(demand.to_render[0].physical_page, phys_a);
    assert_eq!(demand.reusable.len(), 1);

    // 渲染后清脏，第 4 帧全部复用。
    cache.mark_rendered(&[a]).unwrap();
    cache.begin_frame(4).unwrap();
    let demand = cache.process_demand(&[a, b, c]).unwrap();
    assert_eq!(demand.reusable.len(), 3);
    assert!(demand.to_render.is_empty());

    let stats = cache.stats();
    assert_eq!(stats.demand_hits, 2 + 1 + 3);
    assert_eq!(stats.demand_dirty, 1);
    assert_eq!(stats.demand_new_allocations, 3);
}

#[test]
fn region_dirty_marks_only_mapped_pages() {
    let mut cache = cache_with_pool(64);
    cache.begin_frame(1).unwrap();
    let mut grid = Vec::new();
    for y in 0..4 {
        for x in 0..4 {
            grid.push(page(0, x, y));
        }
    }
    cache.process_demand(&grid).unwrap();
    cache.mark_rendered(&grid).unwrap();

    // 标脏中间 2×2 页。
    let rect = PageRect::new(0, 1, 1, 2, 2);
    assert_eq!(cache.mark_region_dirty(rect).unwrap(), 4);
    assert_eq!(cache.mark_region_dirty(rect).unwrap(), 0, "already dirty");
    assert_eq!(cache.dirty_page_count(), 4);

    cache.begin_frame(2).unwrap();
    let demand = cache.process_demand(&grid).unwrap();
    assert_eq!(demand.to_render.len(), 4);
    assert!(demand
        .to_render
        .iter()
        .all(|i| i.reason == DemandReason::Dirty));
    assert_eq!(demand.reusable.len(), 12);
    let rendered: Vec<_> = demand.to_render.iter().map(|i| i.coord).collect();
    cache.mark_rendered(&rendered).unwrap();
    assert_eq!(cache.dirty_page_count(), 0);

    // 区域伸出地址空间自动裁剪；未映射页不计。
    assert_eq!(
        cache
            .mark_region_dirty(PageRect::new(0, 126, 126, 10, 10))
            .unwrap(),
        0
    );
    // mip 越界报错。
    assert!(cache.mark_region_dirty(PageRect::new(8, 0, 0, 1, 1)).is_err());
}

#[test]
fn texel_region_dirty_expands_to_pages() {
    // texel 矩形 (100,100)-(200,200) 跨页边界，覆盖 2×2 页。
    let rect = TexelRect::new(0, 100, 100, 100, 100);
    assert_eq!(
        rect.covering_page_rect(),
        Some(PageRect::new(0, 0, 0, 2, 2))
    );
    // 恰好落在单页内。
    assert_eq!(
        TexelRect::new(0, 128, 0, 1, 1).covering_page_rect(),
        Some(PageRect::new(0, 1, 0, 1, 1))
    );
    // 空矩形 / 完全在空间外。
    assert_eq!(TexelRect::new(0, 0, 0, 0, 10).covering_page_rect(), None);
    assert_eq!(
        TexelRect::new(0, 20000, 0, 10, 10).covering_page_rect(),
        None
    );

    let mut cache = cache_with_pool(16);
    cache.begin_frame(1).unwrap();
    let pages = [page(0, 0, 0), page(0, 1, 0), page(0, 0, 1), page(0, 1, 1)];
    cache.process_demand(&pages).unwrap();
    cache.mark_rendered(&pages).unwrap();
    assert_eq!(cache.mark_texel_region_dirty(rect).unwrap(), 4);
    assert_eq!(cache.dirty_page_count(), 4);
}

// ---------------------------------------------------------------- 地址换算

#[test]
fn virtual_physical_texel_roundtrip() {
    let mut cache = VsmCache::default(); // 1024 页，图集 4096×4096
    assert_eq!(cache.atlas_layout().atlas_texel_size(), (4096, 4096));
    cache.begin_frame(1).unwrap();
    let coords = [
        page(0, 127, 127),
        page(1, 63, 0),
        page(3, 5, 9),
        page(7, 0, 0),
    ];
    cache.process_demand(&coords).unwrap();

    for coord in coords {
        let entry = cache.lookup(coord).unwrap();
        let (ox, oy) = coord.texel_origin();
        for (dx, dy) in [(0, 0), (127, 127), (37, 91)] {
            let (vx, vy) = (ox + dx, oy + dy);
            let phys = cache
                .translate_virtual_texel(coord.mip, vx, vy)
                .unwrap()
                .expect("mapped page must translate");
            assert_eq!(phys.physical_page, entry.physical_page.unwrap());
            assert_eq!((phys.x_in_page, phys.y_in_page), (dx, dy));
            // 逆换算回到同一虚拟 texel。
            let back = cache
                .physical_atlas_texel_to_virtual(phys.atlas_x, phys.atlas_y)
                .expect("allocated atlas texel must invert");
            assert_eq!(back, VirtualTexelCoord::new(coord.mip, vx, vy));
        }
    }

    // 未映射页的 texel → None；非法 texel → Err。
    assert_eq!(cache.translate_virtual_texel(0, 0, 0).unwrap(), None);
    assert!(matches!(
        cache.translate_virtual_texel(0, 16384, 0),
        Err(VsmError::InvalidTexelCoord { .. })
    ));
    assert!(cache.translate_virtual_texel(8, 0, 0).is_err());
    // 空闲物理页的图集 texel 无逆映射。
    let free_origin = cache
        .atlas_layout()
        .page_origin_texel(PhysicalPageId(500))
        .unwrap();
    assert_eq!(
        cache.physical_atlas_texel_to_virtual(free_origin.0, free_origin.1),
        None
    );
}

#[test]
fn encode_page_table_for_gpu_upload() {
    let mut cache = VsmCache::default();
    cache.begin_frame(1).unwrap();
    let coord = page(0, 10, 20);
    cache.process_demand(&[coord]).unwrap();

    let table = cache.encode_page_table(0).unwrap();
    assert_eq!(table.len(), 128 * 128);
    let decoded = PageEntry::decode_u32(table[coord.index_in_mip()]);
    assert_eq!(decoded, cache.lookup(coord).unwrap());
    assert!(decoded.valid && decoded.dirty, "fresh page is dirty");
    // 其余项全部无效。
    assert_eq!(table.iter().filter(|&&bits| bits != 0).count(), 1);
    assert_eq!(cache.encode_page_table(7).unwrap().len(), 1);
    assert!(cache.encode_page_table(8).is_err());
}

// ---------------------------------------------------------------- Clipmap

fn axis_aligned_clipmap() -> Clipmap {
    // 光沿 -Z 传播：right=+X, up=+Y。最细级边长 128 米，
    // texel=1/128 米，页=1 米，原点恰为 (-64,-64)，便于手算校验。
    Clipmap::new(
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -1.0),
        ClipmapConfig {
            level_count: 4,
            finest_extent_world: 128.0,
            extent_scale: 2.0,
            snap_mode: SnapMode::Texel,
        },
    )
    .unwrap()
}

#[test]
fn clipmap_levels_double_extent_and_texel_size() {
    let clipmap = axis_aligned_clipmap();
    let extents: Vec<f64> = clipmap.levels().iter().map(|l| l.extent_world).collect();
    assert_eq!(extents, vec![128.0, 256.0, 512.0, 1024.0]);
    for pair in clipmap.levels().windows(2) {
        assert_eq!(pair[1].texel_world_size, pair[0].texel_world_size * 2.0);
        assert_eq!(pair[1].page_world_size, pair[0].page_world_size * 2.0);
    }
    assert_eq!(clipmap.levels()[0].texel_world_size, 128.0 / 16384.0);
    assert_eq!(clipmap.levels()[0].page_world_size, 1.0);
}

#[test]
fn clipmap_world_to_page_known_coordinates() {
    let clipmap = axis_aligned_clipmap();
    // 相机在原点，落在最细级正中页 (64,64)。
    let center = clipmap.world_to_page(0, Vec3::ZERO).unwrap();
    assert_eq!(center.level, 0);
    assert_eq!(center.page, page(0, 64, 64));
    assert_eq!(clipmap.world_to_texel(0, Vec3::ZERO), Some((8192, 8192)));

    // 深度（沿光向）不影响页归属。
    let p = clipmap
        .world_to_page(0, Vec3::new(10.5, -20.25, 999.0))
        .unwrap();
    assert_eq!(p.page, page(0, 74, 43));

    // 超出本级覆盖 → None；更粗一级可覆盖。
    assert_eq!(clipmap.world_to_page(0, Vec3::new(100.0, 0.0, 0.0)), None);
    assert!(clipmap.world_to_page(1, Vec3::new(100.0, 0.0, 0.0)).is_some());
    assert_eq!(clipmap.world_to_page(99, Vec3::ZERO), None);
}

#[test]
fn clipmap_select_level_picks_finest_covering() {
    let clipmap = axis_aligned_clipmap();
    assert_eq!(clipmap.select_level(Vec3::ZERO), Some(0));
    assert_eq!(clipmap.select_level(Vec3::new(63.0, 0.0, 0.0)), Some(0));
    assert_eq!(clipmap.select_level(Vec3::new(100.0, 0.0, 0.0)), Some(1));
    assert_eq!(clipmap.select_level(Vec3::new(300.0, 0.0, 0.0)), Some(3));
    assert_eq!(clipmap.select_level(Vec3::new(10000.0, 0.0, 0.0)), None);
}

#[test]
fn clipmap_origin_texel_aligned_for_arbitrary_camera_and_light() {
    let clipmap = Clipmap::new(
        Vec3::new(123.456, -78.9, 45.0),
        Vec3::new(0.35, -0.8, 0.49), // 斜射太阳光
        ClipmapConfig::default(),
    )
    .unwrap();
    for level in clipmap.levels() {
        assert!(level.is_texel_aligned(), "level {} not aligned", level.level);
        // 相机投影中心始终在本级覆盖内。
        assert!(level.contains_light_uv(level.center_u, level.center_v));
        // 对齐偏移小于一个 texel。
        let ideal_u = level.center_u - level.extent_world / 2.0;
        assert!((ideal_u - level.origin_u).abs() < level.texel_world_size);
    }
    // 光源基正交归一。
    let (r, u, d) = (
        clipmap.light_right(),
        clipmap.light_up(),
        clipmap.light_direction(),
    );
    assert!(r.dot(u).abs() < 1e-6 && r.dot(d).abs() < 1e-6 && u.dot(d).abs() < 1e-6);
    assert!((r.length() - 1.0).abs() < 1e-6);
}

#[test]
fn clipmap_snapping_moves_origin_in_texel_steps() {
    let mut clipmap = axis_aligned_clipmap();
    let before = clipmap.levels()[0];
    // 相机移动约 1.28 个 texel：原点只能移动整数个 texel（此处 1 个），
    // 阴影 texel 在世界中的位置保持落在同一网格上，不逐帧爬行。
    let changed = clipmap
        .update(Vec3::new(0.01, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0))
        .unwrap();
    let after = clipmap.levels()[0];
    let steps = (after.origin_u - before.origin_u) / before.texel_world_size;
    assert!((steps - steps.round()).abs() < 1e-9);
    assert_eq!(steps.round(), 1.0);
    assert!(changed[0]);

    // 相机不动再更新：所有级原点不变。
    let changed = clipmap
        .update(Vec3::new(0.01, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0))
        .unwrap();
    assert!(changed.iter().all(|&c| !c));

    // 光源方向变化：全部级失效。
    let changed = clipmap
        .update(Vec3::new(0.01, 0.0, 0.0), Vec3::new(0.2, 0.0, -1.0))
        .unwrap();
    assert!(changed.iter().all(|&c| c));
}

#[test]
fn clipmap_page_snap_mode_aligns_to_pages() {
    let clipmap = Clipmap::new(
        Vec3::new(10.3, -4.7, 0.0),
        Vec3::new(0.0, 0.0, -1.0),
        ClipmapConfig {
            level_count: 3,
            finest_extent_world: 128.0,
            extent_scale: 2.0,
            snap_mode: SnapMode::Page,
        },
    )
    .unwrap();
    for level in clipmap.levels() {
        assert!(level.is_page_aligned());
        assert!(level.is_texel_aligned(), "page alignment implies texel");
    }
}

#[test]
fn clipmap_world_to_page_at_mip() {
    let clipmap = axis_aligned_clipmap();
    // 同一世界点在更粗 mip 下落入父页：mip0 (64,64) → mip1 (32,32) → mip3 (8,8)。
    assert_eq!(
        clipmap.world_to_page_at_mip(0, 0, Vec3::ZERO).unwrap().page,
        page(0, 64, 64)
    );
    assert_eq!(
        clipmap.world_to_page_at_mip(0, 1, Vec3::ZERO).unwrap().page,
        page(1, 32, 32)
    );
    assert_eq!(
        clipmap.world_to_page_at_mip(0, 3, Vec3::ZERO).unwrap().page,
        page(3, 8, 8)
    );
    assert_eq!(clipmap.world_to_page_at_mip(0, 8, Vec3::ZERO), None);
}

#[test]
fn clipmap_pages_overlapping_disc() {
    let clipmap = axis_aligned_clipmap();
    // 半径 0.4 米的圆盘在原点附近跨 2×2 页（页边长 1 米）。
    let pages = clipmap.pages_overlapping_disc(0, Vec3::ZERO, 0.4).unwrap();
    assert_eq!(
        pages,
        vec![page(0, 63, 63), page(0, 64, 63), page(0, 63, 64), page(0, 64, 64)]
    );
    // 完全在本级覆盖外 → 空。
    assert!(clipmap
        .pages_overlapping_disc(0, Vec3::new(1000.0, 0.0, 0.0), 1.0)
        .unwrap()
        .is_empty());
    // 级不存在 / 半径非法 → Err。
    assert!(clipmap.pages_overlapping_disc(99, Vec3::ZERO, 1.0).is_err());
    assert!(clipmap.pages_overlapping_disc(0, Vec3::ZERO, -1.0).is_err());
}

#[test]
fn clipmap_invalid_inputs_rejected() {
    assert!(Clipmap::new(Vec3::ZERO, Vec3::ZERO, ClipmapConfig::default()).is_err());
    assert!(Clipmap::new(
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -1.0),
        ClipmapConfig {
            finest_extent_world: 0.0,
            ..Default::default()
        }
    )
    .is_err());
    assert!(Clipmap::new(
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -1.0),
        ClipmapConfig {
            extent_scale: 1.0,
            ..Default::default()
        }
    )
    .is_err());
    assert!(Clipmap::new(
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::new(0.0, 0.0, -1.0),
        ClipmapConfig::default()
    )
    .is_err());

    // 由总范围反推：总边长 1024、4 级 → 最细级 128。
    let clipmap = Clipmap::from_total_extent(
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -1.0),
        1024.0,
        4,
        SnapMode::Texel,
    )
    .unwrap();
    assert_eq!(clipmap.levels()[0].extent_world, 128.0);
    assert_eq!(clipmap.levels()[3].extent_world, 1024.0);
}

// ---------------------------------------------------------------- 集成场景

#[test]
fn clipmap_plus_cache_demand_and_dynamic_invalidation() {
    // 模拟一帧方向光流程：clipmap 最细级内，可见表面包围圆盘产生需求页；
    // 渲染后缓存复用；动态物体移动时标脏其覆盖页，下一帧只重绘这些页。
    let clipmap = axis_aligned_clipmap();
    let mut cache = cache_with_pool(256);

    let needed = clipmap.pages_overlapping_disc(0, Vec3::ZERO, 2.4).unwrap();
    assert!(!needed.is_empty());

    cache.begin_frame(1).unwrap();
    let demand = cache.process_demand(&needed).unwrap();
    assert_eq!(demand.to_render.len(), needed.len());
    let rendered: Vec<_> = demand.to_render.iter().map(|i| i.coord).collect();
    cache.mark_rendered(&rendered).unwrap();

    // 静止帧：全部复用，零渲染。
    cache.begin_frame(2).unwrap();
    let demand = cache.process_demand(&needed).unwrap();
    assert_eq!(demand.reusable.len(), needed.len());
    assert!(demand.to_render.is_empty());

    // 物体在原点附近移动：其圆盘覆盖页标脏，下一帧只重绘脏页。
    let object_pages = clipmap.pages_overlapping_disc(0, Vec3::ZERO, 0.4).unwrap();
    for &coord in &object_pages {
        cache.mark_dirty(coord).unwrap();
    }
    cache.begin_frame(3).unwrap();
    let demand = cache.process_demand(&needed).unwrap();
    assert_eq!(demand.to_render.len(), object_pages.len());
    assert!(demand
        .to_render
        .iter()
        .all(|i| i.reason == DemandReason::Dirty));
    assert_eq!(demand.reusable.len(), needed.len() - object_pages.len());
}
