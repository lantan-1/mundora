//! World-space probe grid: gather + interpolation query.
//!
//! This is the prototype's counterpart of Lumen's *radiance cache* /
//! *irradiance field*: a regular 3D grid of probes, each storing L1 SH
//! incident radiance gathered by tracing the scene SDF in many directions.
//! Shading points query the grid with trilinear interpolation, re-weighted
//! per probe to suppress light leaking through geometry:
//!
//! * **Interior probes** (SDF distance < 0, i.e. inside a wall/floor) are
//!   faded out smoothly as their depth increases — their gathered light
//!   describes the inside of the solid, not the room.
//! * **Back-facing probes** (behind the shading surface relative to its
//!   normal) are down-weighted, DDGI-style.
//! * **Occluded probes** are down-weighted by the SDF soft-shadow factor
//!   along the segment from the shading point to the probe, so a bright
//!   probe on the other side of a wall does not bleed through it. The soft
//!   factor (rather than a binary hit test) keeps the query continuous.
//!
//! All weights are smooth functions and the result is renormalised by the
//! total weight, so moving a query point produces no jumps (tested).

use crate::math::{smoothstep, Rgb, Vec3};
use crate::scene::Scene;
use crate::sh::ShL1;
use std::f32::consts::PI;

/// `count` near-uniform directions on the unit sphere (Fibonacci lattice).
/// Deterministic — no RNG state, no noise, identical results every run,
/// which is what a CPU reference implementation wants. (The GPU version
/// would use fewer, jittered directions + temporal accumulation instead.)
pub fn fibonacci_directions(count: usize) -> Vec<Vec3> {
    let mut dirs = Vec::with_capacity(count);
    // Golden angle in radians.
    let golden_angle = PI * (3.0 - 5.0f32.sqrt());
    for i in 0..count {
        // y goes from +1 to -1 in equal-area steps.
        let y = 1.0 - (i as f32 + 0.5) * 2.0 / count.max(1) as f32;
        let radius = (1.0 - y * y).max(0.0).sqrt();
        let theta = golden_angle * i as f32;
        dirs.push(Vec3::new(radius * theta.cos(), y, radius * theta.sin()));
    }
    dirs
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GatherSettings {
    /// Rays per probe. 64 = coarse/fast, 128 = default, 256 = reference.
    pub directions: usize,
    /// Rays that travel farther than this see sky.
    pub max_distance: f32,
}

impl Default for GatherSettings {
    fn default() -> GatherSettings {
        GatherSettings {
            directions: 128,
            max_distance: 60.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    pub position: Vec3,
    pub sh: ShL1,
    /// Signed distance to scene geometry at the probe position, captured at
    /// gather time. Negative = inside solid geometry.
    pub sdf_distance: f32,
}

impl Probe {
    /// Weight from geometry alone: 0 deep inside a solid, ramping to 1 once
    /// the probe is `fade_distance` clear of the surface. Probes hugging a
    /// wall still contribute (they carry the wall's colour bleed) but less
    /// than free-space probes.
    pub fn geometry_weight(&self, fade_distance: f32) -> f32 {
        smoothstep(-0.05, fade_distance.max(0.01), self.sdf_distance)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QueryOptions {
    /// Apply the SDF soft-shadow occlusion weight per probe (8 short traces
    /// per query). Disable for a pure trilinear blend (cheaper, leakier).
    pub occlusion_weighting: bool,
    /// Apply the back-facing down-weight.
    pub facing_weighting: bool,
}

impl Default for QueryOptions {
    fn default() -> QueryOptions {
        QueryOptions {
            occlusion_weighting: true,
            facing_weighting: true,
        }
    }
}

/// Regular 3D grid of probes covering `[min, max]`.
#[derive(Clone, Debug)]
pub struct ProbeGrid {
    pub min: Vec3,
    pub max: Vec3,
    /// Probe count per axis.
    pub dims: [usize; 3],
    /// Actual spacing per axis (≤ requested spacing; see `new`).
    pub spacing: Vec3,
    /// Row-major, x fastest: `index = x + dims[0] * (y + dims[1] * z)`.
    pub probes: Vec<Probe>,
}

impl ProbeGrid {
    /// Grid covering `[min, max]` with spacing at most `spacing` metres.
    /// The extent is divided into whole cells so probes land exactly on the
    /// bounds, which keeps trilinear mapping trivial.
    pub fn new(min: Vec3, max: Vec3, spacing: f32) -> ProbeGrid {
        assert!(spacing > 0.0, "spacing must be positive");
        let extent = (max - min).component_max(Vec3::ZERO);
        let cells = [
            ((extent.x / spacing).ceil() as usize).max(1),
            ((extent.y / spacing).ceil() as usize).max(1),
            ((extent.z / spacing).ceil() as usize).max(1),
        ];
        let dims = [cells[0] + 1, cells[1] + 1, cells[2] + 1];
        let actual_spacing = Vec3::new(
            extent.x / cells[0] as f32,
            extent.y / cells[1] as f32,
            extent.z / cells[2] as f32,
        );
        let mut probes = Vec::with_capacity(dims[0] * dims[1] * dims[2]);
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let position = min
                        + Vec3::new(
                            x as f32 * actual_spacing.x,
                            y as f32 * actual_spacing.y,
                            z as f32 * actual_spacing.z,
                        );
                    probes.push(Probe {
                        position,
                        sh: ShL1::ZERO,
                        sdf_distance: f32::INFINITY,
                    });
                }
            }
        }
        ProbeGrid {
            min,
            max,
            dims,
            spacing: actual_spacing,
            probes,
        }
    }

    pub fn probe_count(&self) -> usize {
        self.probes.len()
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        x + self.dims[0] * (y + self.dims[1] * z)
    }

    /// Gather incident radiance into every probe by tracing `directions`
    /// Fibonacci rays per probe against the scene SDF and projecting the
    /// returning radiance (direct-lit bounce + sky) into L1 SH.
    ///
    /// Probes are independent, so the work is split across CPU threads with
    /// `std::thread::scope`; results are deterministic regardless of thread
    /// count because each probe's math is self-contained.
    pub fn gather(&mut self, scene: &Scene, settings: GatherSettings) {
        let directions = fibonacci_directions(settings.directions.max(1));
        let solid_angle = 4.0 * PI / directions.len() as f32;
        let max_distance = settings.max_distance;

        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(self.probes.len().max(1));
        let chunk = self.probes.len().div_ceil(threads).max(1);

        std::thread::scope(|scope| {
            for probes in self.probes.chunks_mut(chunk) {
                let directions = &directions;
                scope.spawn(move || {
                    for probe in probes {
                        probe.sdf_distance = scene.sdf_distance(probe.position);
                        let mut sh = ShL1::ZERO;
                        for dir in directions {
                            let radiance = scene.radiance_in_direction(
                                probe.position,
                                *dir,
                                max_distance,
                            );
                            sh.accumulate(*dir, radiance, solid_angle);
                        }
                        probe.sh = sh;
                    }
                });
            }
        });
    }

    /// Indirect irradiance at a world point for a surface with `normal`:
    /// weighted trilinear interpolation of the 8 surrounding probes' SH,
    /// evaluated for `normal`. Points outside the grid clamp to the border
    /// probes. Multiply by `albedo / pi` for diffuse outgoing radiance
    /// (see `query_indirect_radiance`).
    pub fn query_irradiance(&self, point: Vec3, normal: Vec3) -> Rgb {
        self.query_irradiance_with_options(point, normal, QueryOptions::default(), None)
    }

    /// Like `query_irradiance`, but occlusion weighting needs the scene to
    /// trace against; pass it here. Without a scene, occlusion weighting is
    /// skipped (geometry + facing weights still apply).
    pub fn query_irradiance_in_scene(&self, scene: &Scene, point: Vec3, normal: Vec3) -> Rgb {
        self.query_irradiance_with_options(point, normal, QueryOptions::default(), Some(scene))
    }

    pub fn query_irradiance_with_options(
        &self,
        point: Vec3,
        normal: Vec3,
        options: QueryOptions,
        scene: Option<&Scene>,
    ) -> Rgb {
        let n = normal.normalized();
        // Grid-space coordinates, clamped to the probe lattice.
        let rel = Vec3::new(
            (point.x - self.min.x) / self.spacing.x.max(1e-6),
            (point.y - self.min.y) / self.spacing.y.max(1e-6),
            (point.z - self.min.z) / self.spacing.z.max(1e-6),
        );
        let base = [
            (rel.x.floor() as i64).clamp(0, self.dims[0] as i64 - 2),
            (rel.y.floor() as i64).clamp(0, self.dims[1] as i64 - 2),
            (rel.z.floor() as i64).clamp(0, self.dims[2] as i64 - 2),
        ];
        let frac = Vec3::new(
            (rel.x - base[0] as f32).clamp(0.0, 1.0),
            (rel.y - base[1] as f32).clamp(0.0, 1.0),
            (rel.z - base[2] as f32).clamp(0.0, 1.0),
        );

        // Probes within half a cell of a surface fade in; deeper inside a
        // solid they are fully excluded.
        let fade_distance = 0.5 * self.spacing.min_component();
        let ray_origin = point + n * 0.02;

        let mut weighted_sh = ShL1::ZERO;
        let mut total_weight = 0.0f32;

        for dz in 0..2usize {
            for dy in 0..2usize {
                for dx in 0..2usize {
                    let ix = (base[0] as usize + dx).min(self.dims[0] - 1);
                    let iy = (base[1] as usize + dy).min(self.dims[1] - 1);
                    let iz = (base[2] as usize + dz).min(self.dims[2] - 1);
                    let probe = &self.probes[self.index(ix, iy, iz)];

                    let trilinear = (if dx == 0 { 1.0 - frac.x } else { frac.x })
                        * (if dy == 0 { 1.0 - frac.y } else { frac.y })
                        * (if dz == 0 { 1.0 - frac.z } else { frac.z });
                    if trilinear <= 0.0 {
                        continue;
                    }

                    let mut weight = trilinear * probe.geometry_weight(fade_distance);

                    let to_probe = probe.position - point;
                    let probe_distance = to_probe.length();
                    if options.facing_weighting && probe_distance > 1e-4 {
                        // 1 when the probe is in front of the surface,
                        // ~0.05 when directly behind it.
                        let cos = n.dot(to_probe / probe_distance);
                        weight *= 0.05 + 0.95 * smoothstep(-1.0, 0.25, cos);
                    }
                    if options.occlusion_weighting {
                        if let Some(scene) = scene {
                            if probe_distance > 0.05 {
                                // Soft-shadow factor along point→probe.
                                // Squared to make wall leaks die faster
                                // while staying continuous.
                                let vis = scene.soft_shadow(
                                    ray_origin,
                                    to_probe,
                                    probe_distance - 0.02,
                                    16.0,
                                );
                                weight *= vis * vis;
                            }
                        }
                    }

                    if weight > 0.0 {
                        weighted_sh.add_assign_scaled(&probe.sh, weight);
                        total_weight += weight;
                    }
                }
            }
        }

        if total_weight <= 1e-8 {
            // Every surrounding probe is inside geometry / occluded: no
            // indirect light rather than leaking something arbitrary.
            return Rgb::ZERO;
        }
        weighted_sh
            .scaled(1.0 / total_weight)
            .irradiance(n)
    }

    /// Diffuse indirect outgoing radiance: `albedo / pi * irradiance`.
    pub fn query_indirect_radiance(&self, scene: &Scene, point: Vec3, normal: Vec3, albedo: Rgb) -> Rgb {
        albedo.hadamard(self.query_irradiance_in_scene(scene, point, normal)) / PI
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Box3, DirectionalLight};

    fn floor_scene(extra: Vec<Box3>, light_dir: Vec3) -> Scene {
        let mut boxes = vec![Box3::new(
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(20.0, 0.5, 20.0),
            Rgb::splat(0.8),
        )];
        boxes.extend(extra);
        Scene::new(boxes, DirectionalLight::new(light_dir, Rgb::splat(3.0)))
            .with_sky(Rgb::new(0.25, 0.4, 0.7), Rgb::new(0.5, 0.55, 0.6))
    }

    fn single_probe_grid() -> ProbeGrid {
        // Tiny grid whose probes all sit near the origin; the centre probe
        // (index of (1,1,1) in a 3x3x3 lattice is not used directly — tests
        // query at the origin and compare scenes).
        ProbeGrid::new(Vec3::new(-1.0, 0.5, -1.0), Vec3::new(1.0, 2.5, 1.0), 1.0)
    }

    #[test]
    fn fibonacci_directions_are_unit_and_spread() {
        let dirs = fibonacci_directions(256);
        assert_eq!(dirs.len(), 256);
        for d in &dirs {
            assert!((d.length() - 1.0).abs() < 1e-5);
        }
        // Roughly half the directions point up.
        let up = dirs.iter().filter(|d| d.y > 0.0).count();
        assert!((120..=136).contains(&up), "up count {up}");
    }

    #[test]
    fn grid_dims_cover_bounds_with_requested_spacing() {
        let grid = ProbeGrid::new(Vec3::ZERO, Vec3::new(10.0, 3.5, 6.0), 2.0);
        assert_eq!(grid.dims, [6, 3, 4]);
        assert!(grid.spacing.x <= 2.0 && grid.spacing.y <= 2.0 && grid.spacing.z <= 2.0);
        assert_eq!(grid.probe_count(), 6 * 3 * 4);
        // Corner probes sit exactly on the bounds.
        assert_eq!(grid.probes.first().unwrap().position, Vec3::ZERO);
        assert_eq!(
            grid.probes.last().unwrap().position,
            Vec3::new(10.0, 3.5, 6.0)
        );
    }

    #[test]
    fn query_at_probe_position_recovers_that_probe() {
        let scene = floor_scene(vec![], Vec3::new(0.3, 1.0, 0.2));
        let mut grid = ProbeGrid::new(Vec3::new(-2.0, 0.5, -2.0), Vec3::new(2.0, 2.5, 2.0), 1.0);
        grid.gather(&scene, GatherSettings::default());
        // Probe at (0, 1.5, 0): x index 2, y index 1, z index 2.
        let probe = grid.probes[grid.index(2, 1, 2)];
        assert_eq!(probe.position, Vec3::new(0.0, 1.5, 0.0));
        let queried = grid.query_irradiance(probe.position, Vec3::Y);
        let direct = probe.sh.irradiance(Vec3::Y);
        assert!(
            (queried - direct).length() < 1e-4,
            "queried {queried:?} vs probe {direct:?}"
        );
        // And it is meaningfully lit (sky + floor bounce), not zero.
        assert!(direct.luminance() > 0.1);
    }

    #[test]
    fn interpolation_is_continuous_along_a_line() {
        // Station-like clutter: floor, back wall, two pillars.
        let wall = Box3::new(Vec3::new(0.0, 2.5, -3.25), Vec3::new(8.0, 2.5, 0.25), Rgb::new(0.7, 0.65, 0.6));
        let pillar_a = Box3::new(Vec3::new(-2.0, 2.5, -1.0), Vec3::new(0.3, 2.5, 0.3), Rgb::splat(0.6));
        let pillar_b = Box3::new(Vec3::new(2.0, 2.5, -1.0), Vec3::new(0.3, 2.5, 0.3), Rgb::splat(0.6));
        let scene = floor_scene(vec![wall, pillar_a, pillar_b], Vec3::new(-0.4, 0.8, 0.45));
        let mut grid = ProbeGrid::new(Vec3::new(-6.0, 0.5, -2.5), Vec3::new(6.0, 4.5, 2.5), 2.0);
        grid.gather(&scene, GatherSettings::default());

        // Walk a line in front of the pillars; adjacent samples (5 cm apart)
        // must not jump. Threshold is generous vs. the observed smooth
        // variation but far below what a binary weight switch would produce.
        let mut previous: Option<Rgb> = None;
        let mut max_step = 0.0f32;
        for i in 0..=240 {
            let x = -6.0 + i as f32 * 0.05;
            let e = grid.query_irradiance_in_scene(&scene, Vec3::new(x, 1.0, 0.5), Vec3::Y);
            assert!(e.is_finite() && e.min_component() >= 0.0);
            if let Some(prev) = previous {
                max_step = max_step.max((e - prev).length());
            }
            previous = Some(e);
        }
        assert!(max_step < 0.05, "max adjacent step {max_step}");
    }

    #[test]
    fn occluded_probe_is_darker_than_open_probe() {
        // Sun from +x/up. Open scene: floor only. Occluded scene: a tall
        // wall on the sun side of the probe plus a ceiling slab, so most
        // sky and all direct bounce onto the nearby floor is cut off.
        let light_dir = Vec3::new(1.0, 1.0, 0.0);
        let open = floor_scene(vec![], light_dir);
        let wall = Box3::new(Vec3::new(2.0, 2.0, 0.0), Vec3::new(0.25, 2.0, 6.0), Rgb::splat(0.7));
        let ceiling = Box3::new(Vec3::new(-1.0, 3.25, 0.0), Vec3::new(3.0, 0.25, 6.0), Rgb::splat(0.7));
        let occluded = floor_scene(vec![wall, ceiling], light_dir);

        let mut grid_open = single_probe_grid();
        grid_open.gather(&open, GatherSettings::default());
        let mut grid_occluded = single_probe_grid();
        grid_occluded.gather(&occluded, GatherSettings::default());

        let query = Vec3::new(0.0, 1.0, 0.0);
        let e_open = grid_open.query_irradiance_in_scene(&open, query, Vec3::Y);
        let e_occluded = grid_occluded.query_irradiance_in_scene(&occluded, query, Vec3::Y);
        assert!(
            e_occluded.luminance() < 0.7 * e_open.luminance(),
            "occluded {e_occluded:?} should be much darker than open {e_open:?}"
        );
    }

    #[test]
    fn red_wall_bleeds_colour_onto_nearby_probe() {
        // Saturated red wall at x = -2, sun shining onto its +x face; the
        // probe at the origin should pick up a strong red tint, especially
        // for surfaces facing the wall (-x normal).
        let red_wall = Box3::new(
            Vec3::new(-2.25, 2.0, 0.0),
            Vec3::new(0.25, 2.0, 6.0),
            Rgb::new(0.9, 0.05, 0.05),
        );
        let scene = floor_scene(vec![red_wall], Vec3::new(1.0, 0.6, 0.0))
            .with_sky(Rgb::splat(0.15), Rgb::splat(0.15));
        let mut grid = single_probe_grid();
        grid.gather(&scene, GatherSettings::default());

        let facing_wall = grid.query_irradiance_in_scene(
            &scene,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(-1.0, 0.0, 0.0),
        );
        assert!(
            facing_wall.x > 2.0 * facing_wall.y && facing_wall.x > 2.0 * facing_wall.z,
            "expected red-dominant irradiance, got {facing_wall:?}"
        );
        // Directionality: facing away from the wall is much less red.
        let facing_away = grid.query_irradiance_in_scene(&scene, Vec3::new(0.0, 1.0, 0.0), Vec3::X);
        assert!(
            facing_wall.x > 1.5 * facing_away.x,
            "wall-facing {facing_wall:?} vs away {facing_away:?}"
        );
    }

    #[test]
    fn probes_inside_geometry_do_not_leak() {
        // A solid block fills the middle of the grid. Its interior probes
        // gather near-zero (unlit inside faces), but the real check is the
        // weight: geometry_weight must be 0 deep inside, 1 in free space.
        let block = Box3::new(Vec3::new(0.0, 1.5, 0.0), Vec3::new(1.5, 1.5, 1.5), Rgb::splat(0.8));
        let scene = floor_scene(vec![block], Vec3::new(0.3, 1.0, 0.2));
        let mut grid = ProbeGrid::new(Vec3::new(-3.0, 0.5, -3.0), Vec3::new(3.0, 3.5, 3.0), 1.0);
        grid.gather(&scene, GatherSettings::default());

        let centre = grid.probes[grid.index(3, 1, 3)]; // (0, 1.5, 0), block centre
        assert!(centre.sdf_distance < -1.0);
        assert_eq!(centre.geometry_weight(0.5), 0.0);
        let free = grid.probes[grid.index(0, 3, 0)]; // (-3, 3.5, -3), open air
        assert!(free.sdf_distance > 0.5);
        assert_eq!(free.geometry_weight(0.5), 1.0);

        // Query just outside the block still returns sane, finite light.
        let e = grid.query_irradiance_in_scene(&scene, Vec3::new(1.7, 1.5, 0.0), Vec3::X);
        assert!(e.is_finite() && e.luminance() > 0.0);
    }
}
