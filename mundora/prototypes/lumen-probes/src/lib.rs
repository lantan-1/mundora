//! Lumen probe prototype — CPU reference implementation of the
//! "distance-field tracing → probe gather → irradiance interpolation" slice
//! of UE5's Lumen global illumination, built from scratch (structure and
//! parameters informed by the Lumen subsystem layout; no UE5 code).
//!
//! Pipeline implemented here:
//! 1. **Scene** ([`scene`]): axis-aligned boxes with albedo/emissive, an
//!    exact analytic SDF of their union, sphere-traced ray queries, SDF
//!    soft shadows, sun + gradient sky. Stands in for Lumen's surface cache
//!    + mesh/global distance fields.
//! 2. **Gather** ([`probe::ProbeGrid::gather`]): a regular 3D probe grid
//!    (radiance-cache / irradiance-field analogue); each probe traces
//!    Fibonacci-distributed rays, integrates direct-lit bounce + sky, and
//!    projects the result into L1 spherical harmonics ([`sh`]).
//! 3. **Query** ([`probe::ProbeGrid::query_irradiance`]): trilinear
//!    interpolation of the 8 surrounding probes with geometry / facing /
//!    occlusion re-weighting to suppress leaks, evaluated for the shading
//!    normal.
//!
//! Not implemented (see README for the full对照表): surface-cache card
//! capture, voxelised mesh SDFs, screen-space probes, temporal denoising,
//! reflections, multi-bounce feedback.
//!
//! # Example
//! ```rust
//! use lumen_probes::{station_platform_scene, GatherSettings, ProbeGrid, Vec3};
//!
//! let scene = station_platform_scene();
//! let mut grid = ProbeGrid::new(
//!     Vec3::new(-10.0, 0.5, -3.0),
//!     Vec3::new(10.0, 4.0, 3.0),
//!     2.0,
//! );
//! grid.gather(&scene, GatherSettings::default());
//! let irradiance = grid.query_irradiance_in_scene(&scene, Vec3::new(0.0, 1.0, 0.0), Vec3::Y);
//! assert!(irradiance.luminance() > 0.0);
//! ```

pub mod math;
pub mod probe;
pub mod scene;
pub mod sh;

pub use math::{Rgb, Vec3};
pub use probe::{fibonacci_directions, GatherSettings, Probe, ProbeGrid, QueryOptions};
pub use scene::{Box3, DirectionalLight, Hit, Scene, TraceSettings};
pub use sh::ShL1;

/// A metro-station platform vignette used by the demo and tests: platform
/// slab, tiled back wall, pillars, benches, a red advertisement panel
/// (colour-bleed source), an emissive sign, and a ceiling with the track
/// side (+z) open to the sky. X runs along the platform, Y is up, the wall
/// is at z = -4, the platform edge / tracks toward +z. Units: metres.
pub fn station_platform_scene() -> Scene {
    let concrete = Rgb::new(0.55, 0.55, 0.57);
    let tile = Rgb::new(0.75, 0.72, 0.66);
    let mut boxes = vec![
        // Platform slab, top surface at y = 0.
        Box3::new(Vec3::new(0.0, -0.25, -1.0), Vec3::new(14.0, 0.25, 3.0), concrete),
        // Track bed, 1.2 m below platform level.
        Box3::new(Vec3::new(0.0, -1.45, 3.5), Vec3::new(14.0, 0.25, 1.5), Rgb::new(0.25, 0.25, 0.27)),
        // Back wall.
        Box3::new(Vec3::new(0.0, 2.5, -4.25), Vec3::new(14.0, 2.5, 0.25), tile),
        // Ceiling over the platform (open over the tracks).
        Box3::new(Vec3::new(0.0, 5.25, -2.0), Vec3::new(14.0, 0.25, 2.5), Rgb::new(0.6, 0.6, 0.62)),
        // Red advertisement panel on the back wall — colour bleed source.
        Box3::new(Vec3::new(-4.0, 1.8, -3.95), Vec3::new(1.8, 1.1, 0.05), Rgb::new(0.85, 0.08, 0.06)),
        // Blue panel further along, for contrast.
        Box3::new(Vec3::new(5.0, 1.8, -3.95), Vec3::new(1.8, 1.1, 0.05), Rgb::new(0.08, 0.25, 0.8)),
        // Emissive station sign hanging under the ceiling.
        Box3::new(Vec3::new(0.0, 4.2, -1.0), Vec3::new(2.2, 0.35, 0.08), Rgb::splat(0.9))
            .with_emissive(Rgb::new(0.9, 0.95, 1.0) * 1.5),
    ];
    // Pillars along the platform.
    for x in [-10.0, -6.0, -2.0, 2.0, 6.0, 10.0] {
        boxes.push(Box3::new(
            Vec3::new(x, 2.5, -0.8),
            Vec3::new(0.3, 2.5, 0.3),
            Rgb::new(0.65, 0.66, 0.7),
        ));
    }
    // Benches against the wall.
    for x in [-7.5, 0.5, 8.0] {
        boxes.push(Box3::new(
            Vec3::new(x, 0.25, -3.4),
            Vec3::new(1.1, 0.25, 0.3),
            Rgb::new(0.45, 0.32, 0.2),
        ));
    }
    Scene::new(
        boxes,
        // Sun slanting in from the open track side.
        DirectionalLight::new(Vec3::new(-0.35, 0.75, 0.55), Rgb::new(3.2, 3.0, 2.7)),
    )
    .with_sky(Rgb::new(0.22, 0.38, 0.7), Rgb::new(0.6, 0.65, 0.72))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn station_scene_gathers_and_queries() {
        let scene = station_platform_scene();
        let mut grid = ProbeGrid::new(Vec3::new(-10.0, 0.5, -3.0), Vec3::new(10.0, 4.0, 3.0), 2.0);
        grid.gather(
            &scene,
            GatherSettings {
                directions: 64,
                ..GatherSettings::default()
            },
        );
        // Platform centre: lit by sky + bounce.
        let centre = grid.query_irradiance_in_scene(&scene, Vec3::new(0.0, 1.0, 0.0), Vec3::Y);
        assert!(centre.luminance() > 0.05, "centre {centre:?}");
        // In front of the red panel, facing it: red tint vs. a neutral spot.
        let near_red = grid.query_irradiance_in_scene(
            &scene,
            Vec3::new(-4.0, 1.5, -2.5),
            Vec3::new(0.0, 0.0, -1.0),
        );
        let neutral = grid.query_irradiance_in_scene(
            &scene,
            Vec3::new(0.5, 1.5, -2.5),
            Vec3::new(0.0, 0.0, -1.0),
        );
        assert!(
            near_red.x > neutral.x,
            "red panel should raise red irradiance: {near_red:?} vs {neutral:?}"
        );
    }
}
