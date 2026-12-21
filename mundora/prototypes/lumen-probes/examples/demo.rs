//! Demo: gather probes over the station platform scene and print indirect
//! irradiance at a few shading points. Run with `cargo run --release --example demo`.

use lumen_probes::{station_platform_scene, GatherSettings, ProbeGrid, Vec3};
use std::time::Instant;

fn main() {
    let scene = station_platform_scene();
    let mut grid = ProbeGrid::new(Vec3::new(-10.0, 0.5, -3.0), Vec3::new(10.0, 4.0, 3.0), 2.0);
    println!(
        "scene: {} boxes; probe grid {:?} = {} probes, spacing {:?}",
        scene.boxes.len(),
        grid.dims,
        grid.probe_count(),
        grid.spacing
    );

    let settings = GatherSettings::default();
    let start = Instant::now();
    grid.gather(&scene, settings);
    println!(
        "gather: {} directions/probe in {:?}",
        settings.directions,
        start.elapsed()
    );

    let inside = grid.probes.iter().filter(|p| p.sdf_distance < 0.0).count();
    println!("probes inside geometry (down-weighted at query): {inside}");

    let samples: [(&str, Vec3, Vec3); 6] = [
        ("platform centre, up", Vec3::new(0.0, 0.05, 0.0), Vec3::Y),
        ("in front of bench near wall, up", Vec3::new(0.0, 0.05, -2.6), Vec3::Y),
        ("in front of red panel, facing wall", Vec3::new(-4.0, 1.5, -2.4), Vec3::new(0.0, 0.0, -1.0)),
        ("in front of blue panel, facing wall", Vec3::new(5.0, 1.5, -2.4), Vec3::new(0.0, 0.0, -1.0)),
        ("under ceiling sign, up", Vec3::new(0.0, 1.0, -1.0), Vec3::Y),
        ("platform edge over tracks, up", Vec3::new(3.0, 0.05, 1.8), Vec3::Y),
    ];
    for (label, point, normal) in samples {
        let e = grid.query_irradiance_in_scene(&scene, point, normal);
        println!(
            "{label:42} irradiance = ({:.3}, {:.3}, {:.3})  luminance {:.3}",
            e.x,
            e.y,
            e.z,
            e.luminance()
        );
    }
}
