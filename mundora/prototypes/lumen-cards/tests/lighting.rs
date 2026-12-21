use lumen_cards::{red_wall_scene, Aabb, DirectionalLight, Scene, Settings, SurfaceCache, Vec3};
use std::f32::consts::PI;

fn settings() -> Settings {
    Settings { page_side: 16, bounce_rays: 128, ..Settings::default() }
}

fn floor(cache: &SurfaceCache, x: f32) -> Vec3 {
    cache.sample_indirect(Vec3::new(x, 0.0, 0.0), Vec3::Z)
}

#[test]
fn red_wall_bleeds_onto_white_floor_without_direct_light() {
    let mut scene = red_wall_scene();
    let cache = SurfaceCache::capture(&scene, settings()).unwrap();
    assert!(cache.pages().len() > 1);
    let card = cache.meshes()[0].faces[4];
    let r = card.rect;
    let t = cache.pages()[r.page][r.y * cache.page_side() + r.x];
    assert_eq!(t.albedo, Vec3::splat(0.8));
    assert_eq!(t.direct, Vec3::ZERO);
    let sampled = cache.sample_indirect(card.texel_center(0, 0), Vec3::Z);
    assert!((sampled * PI - t.indirect).length() < 1e-6);

    let near = floor(&cache, 0.125);
    let far = floor(&cache, 3.875);
    assert!(near.x > 0.25 && near.x > 5.0 * far.x && far.x > 0.0);
    assert!(near.x > 10.0 * near.y && near.y > near.z && near.z > 0.0);

    scene.objects[1].albedo = Vec3::splat(0.9);
    let white = SurfaceCache::capture(&scene, settings()).unwrap();
    let neutral = floor(&white, 0.125);
    assert!((neutral - Vec3::splat(near.x)).length() < 1e-6);

    scene.lights.clear();
    let dark = SurfaceCache::capture(&scene, settings()).unwrap();
    assert_eq!(floor(&dark, 0.125), Vec3::ZERO);
}

#[test]
fn capture_order_and_atlas_paging_do_not_affect_bounce() {
    let mut scene = red_wall_scene();
    let first = SurfaceCache::capture(&scene, settings()).unwrap();
    scene.objects.reverse();
    let second = SurfaceCache::capture(&scene, Settings { page_side: 64, ..settings() }).unwrap();
    assert_eq!(second.pages().len(), 1);
    for i in 0..=40 {
        let x = i as f32 * 0.1;
        assert_eq!(floor(&first, x), floor(&second, x));
    }
}

#[test]
fn indirect_is_continuous_across_texel_centers_and_edges() {
    let cache = SurfaceCache::capture(&red_wall_scene(), settings()).unwrap();
    let mut previous = floor(&cache, -0.25);
    assert_eq!(previous, Vec3::ZERO);
    let mut peak = 0.0_f32;
    for i in 1..=4500 {
        let x = i as f32 * 0.001 - 0.25;
        let current = floor(&cache, x);
        assert!((current - previous).length() < 0.002, "jump at {x}");
        peak = peak.max(current.x);
        previous = current;
    }
    assert!(peak > 0.25);
    assert_eq!(previous, Vec3::ZERO);
    let p = Vec3::new(0.5, 0.0, 0.0);
    assert_eq!(cache.sample_indirect(p, -Vec3::Z), Vec3::ZERO);
    assert_eq!(cache.sample_indirect(p, Vec3::ZERO), Vec3::ZERO);
    let halfway = cache.sample_indirect(p + Vec3::Z * 0.125, Vec3::Z);
    assert!((halfway - floor(&cache, 0.5) * 0.5).length() < 1e-6);
}

#[test]
fn sdf_blocker_casts_a_shadow_and_direct_does_not_leak_into_indirect() {
    let mut scene = Scene {
        objects: vec![Aabb {
            center: Vec3::new(0.0, 0.0, -0.5),
            half: Vec3::new(1.0, 0.5, 0.5),
            albedo: Vec3::splat(0.5),
        }],
        lights: vec![DirectionalLight {
            to_light: Vec3::Z * 2.0,
            irradiance: Vec3::splat(4.0),
        }],
    };
    let config = Settings { texels_per_meter: 1.0, ..settings() };
    let direct = |cache: &SurfaceCache, x: usize| {
        let r = cache.meshes()[0].faces[4].rect;
        cache.pages()[r.page][r.y * cache.page_side() + r.x + x].direct
    };
    let clear = SurfaceCache::capture(&scene, config).unwrap();
    assert_eq!(direct(&clear, 0), Vec3::splat(2.0));
    assert_eq!(floor(&clear, -0.5), Vec3::ZERO);

    scene.objects.push(Aabb {
        center: Vec3::new(-0.5, 0.0, 1.0),
        half: Vec3::splat(0.25),
        albedo: Vec3::ZERO,
    });
    let blocked = SurfaceCache::capture(&scene, config).unwrap();
    assert_eq!(direct(&blocked, 0), Vec3::ZERO);
    assert_eq!(direct(&blocked, 1), Vec3::splat(2.0));
    assert_eq!(floor(&blocked, -0.5), Vec3::ZERO);
}
