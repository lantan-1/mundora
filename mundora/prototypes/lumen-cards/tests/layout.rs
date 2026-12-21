use lumen_cards::{Aabb, CaptureError, Rect, Scene, Settings, Shelf, SurfaceCache, Vec3};

fn check_layout(rects: &[Rect], side: usize, count: usize) {
    let mut occupied = vec![vec![false; side * side]; count];
    for r in rects {
        assert!(r.width > 0 && r.x + r.width <= side);
        assert!(r.height > 0 && r.y + r.height <= side);
        for y in r.y..r.y + r.height {
            for x in r.x..r.x + r.width {
                let cell = &mut occupied[r.page][y * side + x];
                assert!(!*cell, "overlap at ({x}, {y}) in {r:?}");
                *cell = true;
            }
        }
    }
    assert!(occupied.iter().all(|page| page.contains(&true)));
}

#[test]
fn mixed_shelves_do_not_overlap_across_rows_or_pages() {
    let mut shelf = Shelf::new(16);
    assert_eq!(shelf.page_count(), 0);
    let rects: Vec<_> = (0..100)
        .map(|i| shelf.allocate(1 + (i * 7) % 16, 1 + (i * 3) % 13).unwrap())
        .collect();
    assert!(shelf.page_count() > 1);
    check_layout(&rects, 16, shelf.page_count());
}

#[test]
fn exact_fit_and_failed_allocations_preserve_shelf() {
    let mut shelf = Shelf::new(8);
    shelf.allocate(3, 6).unwrap();
    assert_eq!(shelf.allocate(9, 1), Err(CaptureError::InvalidRect));
    assert_eq!(shelf.allocate(1, 0), Err(CaptureError::InvalidRect));
    let r = shelf.allocate(5, 4).unwrap();
    assert_eq!((r.page, r.x, r.y), (0, 3, 0));
    let r = shelf.allocate(8, 2).unwrap();
    assert_eq!((r.page, r.x, r.y), (0, 0, 6));
    let r = shelf.allocate(8, 8).unwrap();
    assert_eq!((r.page, r.x, r.y), (1, 0, 0));
}

fn box_scene() -> Scene {
    Scene {
        objects: vec![Aabb {
            center: Vec3::new(1.0, -1.0, 3.0),
            half: Vec3::new(1.0, 0.5, 0.25),
            albedo: Vec3::ONE,
        }],
        lights: vec![],
    }
}

#[test]
fn six_faces_round_trip_world_and_texel_coordinates() {
    let scene = box_scene();
    let settings = Settings {
        page_side: 8,
        texels_per_meter: 3.5,
        ..Settings::default()
    };
    let cache = SurfaceCache::capture(&scene, settings).unwrap();
    let cards = cache.meshes()[0].faces;
    let normals = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    let sizes = [(4, 2), (4, 2), (2, 7), (2, 7), (7, 4), (7, 4)];
    check_layout(&cards.map(|c| c.rect), 8, cache.pages().len());
    for (i, card) in cards.iter().enumerate() {
        assert_eq!(card.normal, normals[i]);
        assert_eq!(card.u.cross(card.v), card.normal);
        let r = card.rect;
        assert_eq!((r.width, r.height), sizes[i]);
        for y in 0..r.height {
            for x in 0..r.width {
                let p = card.texel_center(x, y);
                assert!(scene.sdf(p).abs() < 1e-6);
                assert!(scene.sdf(p + card.normal * 0.01) > 0.0);
                let ([u, v], d) = card.project(p);
                assert!(d.abs() < 1e-6);
                assert!((u * r.width as f32 - 0.5 - x as f32).abs() < 1e-5);
                assert!((v * r.height as f32 - 0.5 - y as f32).abs() < 1e-5);
            }
        }
    }
}

#[test]
fn invalid_inputs_fail_before_capture() {
    let mut scene = box_scene();
    let mut settings = Settings { page_side: 7, ..Settings::default() };
    assert!(matches!(SurfaceCache::capture(&scene, settings), Err(CaptureError::InvalidRect)));
    settings.bounce_rays = 0;
    assert!(matches!(SurfaceCache::capture(&scene, settings), Err(CaptureError::InvalidSettings)));
    scene.objects[0].half.x = f32::NAN;
    assert!(matches!(
        SurfaceCache::capture(&scene, Settings::default()),
        Err(CaptureError::InvalidObject)
    ));
}
