use lumen_cards::{red_wall_scene, Settings, SurfaceCache, Vec3};

fn main() {
    let settings = Settings {
        page_side: 16,
        bounce_rays: 128,
        ..Settings::default()
    };
    let cache = SurfaceCache::capture(&red_wall_scene(), settings).unwrap();
    println!("{} cards on {} pages", cache.meshes().len() * 6, cache.pages().len());
    println!(" x (m)      indirect R        G        B");
    for x in [0.125, 0.5, 1.0, 2.0, 3.0, 3.875] {
        let c = cache.sample_indirect(Vec3::new(x, 0.0, 0.0), Vec3::Z);
        println!("{x:6.3}        {:8.5} {:8.5} {:8.5}", c.x, c.y, c.z);
    }
}
