//! Analytic scene: axis-aligned boxes, their signed distance field (SDF),
//! sphere-traced ray queries, and SDF shadow visibility.
//!
//! This stands in for two Lumen subsystems at once:
//! * the *distance field* (per-mesh SDFs composited into a global distance
//!   field in UE5; here the exact analytic SDF of the box union), and
//! * the *surface cache* (UE5 captures albedo/normal/emissive into card
//!   atlases; here each box carries a constant albedo + emissive, read
//!   directly at the hit point).
//!
//! Units are metres. Radiance convention: outgoing diffuse radiance from a
//! lit surface is
//! `albedo * (light_color * NdotL * visibility + sky_ambient_term) + emissive`
//! (the `1/pi` of a Lambertian BRDF is folded into light/sky intensities;
//! see `sh::ShL1::irradiance` for the matching query-side convention). The
//! sky ambient term is a hemispheric approximation of sky light in the
//! surface cache's direct lighting — without it, sun-shadowed surfaces
//! (e.g. a station wall under a ceiling) would bounce exactly zero.

use crate::math::{Rgb, Vec3};

/// One axis-aligned box with constant material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub center: Vec3,
    /// Half extents along each axis (all components must be > 0).
    pub half_extents: Vec3,
    pub albedo: Rgb,
    pub emissive: Rgb,
}

impl Box3 {
    pub fn new(center: Vec3, half_extents: Vec3, albedo: Rgb) -> Box3 {
        debug_assert!(
            half_extents.x > 0.0 && half_extents.y > 0.0 && half_extents.z > 0.0,
            "half_extents must be positive"
        );
        Box3 {
            center,
            half_extents,
            albedo,
            emissive: Rgb::ZERO,
        }
    }

    pub fn with_emissive(mut self, emissive: Rgb) -> Box3 {
        self.emissive = emissive;
        self
    }

    pub fn min(&self) -> Vec3 {
        self.center - self.half_extents
    }

    pub fn max(&self) -> Vec3 {
        self.center + self.half_extents
    }

    /// Exact signed distance to the box surface: positive outside, zero on
    /// the surface, negative inside (magnitude = distance to nearest face).
    ///
    /// Standard formula: with `q = |p - center| - half_extents`, the outside
    /// part is `length(max(q, 0))` and the inside part is
    /// `min(max(q.x, q.y, q.z), 0)`; at most one of them is non-zero.
    pub fn sdf(&self, p: Vec3) -> f32 {
        let q = (p - self.center).abs() - self.half_extents;
        let outside = q.component_max(Vec3::ZERO).length();
        let inside = q.max_component().min(0.0);
        outside + inside
    }
}

/// Directional (sun) light. `direction_to_light` points *toward* the light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectionalLight {
    pub direction_to_light: Vec3,
    /// Radiance scale (linear RGB); folds in the Lambertian `1/pi`.
    pub color: Rgb,
}

impl DirectionalLight {
    pub fn new(direction_to_light: Vec3, color: Rgb) -> DirectionalLight {
        DirectionalLight {
            direction_to_light: direction_to_light.normalized(),
            color,
        }
    }
}

/// A sphere-traced ray hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub point: Vec3,
    /// Surface normal from the SDF gradient (unit length).
    pub normal: Vec3,
    /// Distance along the ray from the origin.
    pub distance: f32,
    /// Index of the box that owns the nearest surface at the hit point.
    pub box_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceSettings {
    pub max_steps: usize,
    /// Hit when the SDF drops below `epsilon + distance * epsilon_growth`.
    /// Growing epsilon with distance mirrors cone tracing: far hits need
    /// less precision and converge in far fewer steps at grazing angles.
    pub epsilon: f32,
    pub epsilon_growth: f32,
    /// Smallest march step; prevents crawling when starting near a surface.
    pub min_step: f32,
}

impl Default for TraceSettings {
    fn default() -> TraceSettings {
        TraceSettings {
            max_steps: 256,
            epsilon: 1e-3,
            epsilon_growth: 5e-4,
            min_step: 1e-3,
        }
    }
}

/// The whole analytic scene: boxes + sun + sky.
#[derive(Clone, Debug)]
pub struct Scene {
    pub boxes: Vec<Box3>,
    pub light: DirectionalLight,
    pub sky_zenith: Rgb,
    pub sky_horizon: Rgb,
    /// Strength of the hemispheric sky-ambient term in surface radiance,
    /// relative to `sky_horizon`. 0 disables it (pure sun bounce).
    pub sky_ambient: f32,
}

impl Scene {
    pub fn new(boxes: Vec<Box3>, light: DirectionalLight) -> Scene {
        Scene {
            boxes,
            light,
            sky_zenith: Rgb::new(0.20, 0.35, 0.65),
            sky_horizon: Rgb::new(0.55, 0.62, 0.70),
            sky_ambient: 0.3,
        }
    }

    pub fn with_sky(mut self, zenith: Rgb, horizon: Rgb) -> Scene {
        self.sky_zenith = zenith;
        self.sky_horizon = horizon;
        self
    }

    /// Signed distance to the scene (minimum over all boxes) plus the index
    /// of the closest box. Empty scene: `(+inf, None)`.
    pub fn sdf(&self, p: Vec3) -> (f32, Option<usize>) {
        let mut best = f32::INFINITY;
        let mut best_index = None;
        for (i, b) in self.boxes.iter().enumerate() {
            let d = b.sdf(p);
            if d < best {
                best = d;
                best_index = Some(i);
            }
        }
        (best, best_index)
    }

    pub fn sdf_distance(&self, p: Vec3) -> f32 {
        self.sdf(p).0
    }

    /// Surface normal via central differences of the scene SDF.
    pub fn normal_at(&self, p: Vec3) -> Vec3 {
        // 1 mm probe offset: exact on box faces, averaged (rounded) on edges,
        // which is what we want for lighting anyway.
        let e = 1e-3;
        let dx = self.sdf_distance(p + Vec3::X * e) - self.sdf_distance(p - Vec3::X * e);
        let dy = self.sdf_distance(p + Vec3::Y * e) - self.sdf_distance(p - Vec3::Y * e);
        let dz = self.sdf_distance(p + Vec3::Z * e) - self.sdf_distance(p - Vec3::Z * e);
        let g = Vec3::new(dx, dy, dz);
        if g.length_squared() > 1e-18 {
            g.normalized()
        } else {
            Vec3::Y
        }
    }

    /// Sphere tracing: repeatedly advance by the SDF value, which is a
    /// guaranteed empty sphere around the current point, so the ray can
    /// never step through a surface. Returns `None` on a miss within
    /// `max_distance`.
    ///
    /// Rays starting *inside* geometry are handled by stepping `|d|` (the
    /// distance to the nearest face) and only accepting a hit after moving,
    /// so an interior probe sees the inside of its surrounding walls instead
    /// of an immediate self-hit at `t = 0`.
    pub fn trace(&self, origin: Vec3, direction: Vec3, max_distance: f32) -> Option<Hit> {
        self.trace_with_settings(origin, direction, max_distance, TraceSettings::default())
    }

    pub fn trace_with_settings(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        settings: TraceSettings,
    ) -> Option<Hit> {
        let dir = direction.normalized();
        if dir == Vec3::ZERO || max_distance <= 0.0 {
            return None;
        }
        let mut t = 0.0f32;
        for _ in 0..settings.max_steps {
            let p = origin + dir * t;
            let (d, index) = self.sdf(p);
            let eps = settings.epsilon + t * settings.epsilon_growth;
            if d <= eps && t > 1e-4 {
                return Some(Hit {
                    point: p,
                    normal: self.normal_at(p),
                    distance: t,
                    box_index: index?,
                });
            }
            // Outside: d is a safe step. Inside (d < 0): |d| reaches at most
            // the nearest face, also safe.
            t += d.abs().max(settings.min_step);
            if t > max_distance {
                return None;
            }
        }
        None
    }

    /// Hard shadow visibility of the sun from a surface point: 1 = lit,
    /// 0 = occluded (or back-facing).
    pub fn shadow_visibility(&self, point: Vec3, normal: Vec3) -> f32 {
        let to_light = self.light.direction_to_light;
        if normal.dot(to_light) <= 0.0 {
            return 0.0;
        }
        // Bias off the surface so the ray does not immediately re-hit it.
        let origin = point + normal * 0.02 + to_light * 0.01;
        match self.trace(origin, to_light, 200.0) {
            Some(_) => 0.0,
            None => 1.0,
        }
    }

    /// Soft shadow factor from SDF sphere tracing (the classic
    /// `min(k * d / t)` penumbra estimate): 1 = fully lit, 0 = umbra,
    /// in between near occluder silhouettes. `k` controls penumbra width —
    /// larger is sharper. Lumen's distance-field shadows use the same idea.
    pub fn soft_shadow(&self, origin: Vec3, direction: Vec3, max_distance: f32, k: f32) -> f32 {
        let dir = direction.normalized();
        if dir == Vec3::ZERO {
            return 1.0;
        }
        let mut result = 1.0f32;
        let mut t = 0.02f32;
        for _ in 0..256 {
            if t >= max_distance {
                break;
            }
            let d = self.sdf_distance(origin + dir * t);
            if d < 1e-3 {
                return 0.0;
            }
            result = result.min(k * d / t);
            // Cap the step so the penumbra estimate samples the silhouette
            // region instead of leaping over it in one giant SDF step.
            t += d.clamp(0.02, 0.5);
        }
        result.clamp(0.0, 1.0)
    }

    /// Sun visibility with soft penumbra, as used by the probe gather.
    pub fn sun_visibility_soft(&self, point: Vec3, normal: Vec3) -> f32 {
        let to_light = self.light.direction_to_light;
        if normal.dot(to_light) <= 0.0 {
            return 0.0;
        }
        let origin = point + normal * 0.02;
        // k = 32: sharp penumbra; also keeps the self-shadow term
        // min(1, k * NdotL) at 1 for all but extremely grazing light.
        self.soft_shadow(origin, to_light, 200.0, 32.0)
    }

    /// Sky radiance in a direction: horizon→zenith gradient above the
    /// horizon, darkened horizon colour below it (ground bounce stand-in).
    pub fn sky_radiance(&self, direction: Vec3) -> Rgb {
        let dir = direction.normalized();
        if dir.y >= 0.0 {
            let t = dir.y.sqrt();
            self.sky_horizon.lerp(self.sky_zenith, t)
        } else {
            self.sky_horizon * (0.35 + 0.65 * (1.0 + dir.y).max(0.0))
        }
    }

    /// Radiance arriving at `origin` from `direction` — the core gather
    /// query. A hit returns that surface's direct-lit bounce radiance
    /// (`albedo * sun * NdotL * visibility + emissive`); a miss returns sky.
    /// This is one bounce of indirect light, exactly what a probe integrates.
    pub fn radiance_in_direction(&self, origin: Vec3, direction: Vec3, max_distance: f32) -> Rgb {
        match self.trace(origin, direction, max_distance) {
            Some(hit) => {
                let b = &self.boxes[hit.box_index];
                let n_dot_l = hit
                    .normal
                    .dot(self.light.direction_to_light)
                    .max(0.0);
                let visibility = if n_dot_l > 0.0 {
                    self.sun_visibility_soft(hit.point, hit.normal)
                } else {
                    0.0
                };
                // Hemispheric sky ambient: up-facing surfaces receive the
                // most sky light, down-facing the least. No occlusion term
                // (a cone-traced sky-visibility/AO factor is future work).
                let hemisphere = 0.5 + 0.5 * hit.normal.y;
                let ambient = self.sky_horizon * (self.sky_ambient * hemisphere);
                b.albedo.hadamard(self.light.color * (n_dot_l * visibility) + ambient)
                    + b.emissive
            }
            None => self.sky_radiance(direction),
        }
    }

    /// Axis-aligned bounds of all boxes; `None` for an empty scene.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut iter = self.boxes.iter();
        let first = iter.next()?;
        let (mut lo, mut hi) = (first.min(), first.max());
        for b in iter {
            lo = lo.component_min(b.min());
            hi = hi.component_max(b.max());
        }
        Some((lo, hi))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_box() -> Box3 {
        // Half extents (1, 2, 3) so each axis gives a distinct known value.
        Box3::new(Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0), Rgb::ONE)
    }

    fn scene_with(boxes: Vec<Box3>) -> Scene {
        Scene::new(
            boxes,
            DirectionalLight::new(Vec3::new(0.0, 1.0, 0.0), Rgb::ONE),
        )
    }

    #[test]
    fn box_sdf_known_values() {
        let b = unit_box();
        // Outside, face-on along each axis.
        assert!((b.sdf(Vec3::new(2.0, 0.0, 0.0)) - 1.0).abs() < 1e-6);
        assert!((b.sdf(Vec3::new(0.0, -5.0, 0.0)) - 3.0).abs() < 1e-6);
        assert!((b.sdf(Vec3::new(0.0, 0.0, 3.5)) - 0.5).abs() < 1e-6);
        // Outside a corner: offset (1,1,1) past the corner -> sqrt(3).
        let corner = b.sdf(Vec3::new(2.0, 3.0, 4.0));
        assert!((corner - 3.0f32.sqrt()).abs() < 1e-6, "corner sdf {corner}");
        // On the surface.
        assert!(b.sdf(Vec3::new(1.0, 0.5, -1.0)).abs() < 1e-6);
        assert!(b.sdf(Vec3::new(-1.0, 2.0, 3.0)).abs() < 1e-6);
        // Inside: centre is 1 m from the nearest (x) face.
        assert!((b.sdf(Vec3::ZERO) + 1.0).abs() < 1e-6);
        // Inside, off-centre: 0.5 m from the +x face.
        assert!((b.sdf(Vec3::new(0.5, 0.0, 0.0)) + 0.5).abs() < 1e-6);
        assert!((b.sdf(Vec3::new(0.0, 1.9, 0.0)) + 0.1).abs() < 1e-6);
    }

    #[test]
    fn scene_sdf_is_minimum_and_reports_closest_box() {
        let scene = scene_with(vec![
            Box3::new(Vec3::new(-5.0, 0.0, 0.0), Vec3::ONE, Rgb::ONE),
            Box3::new(Vec3::new(5.0, 0.0, 0.0), Vec3::ONE, Rgb::ONE),
        ]);
        let (d, idx) = scene.sdf(Vec3::new(2.0, 0.0, 0.0));
        assert!((d - 2.0).abs() < 1e-6);
        assert_eq!(idx, Some(1));
        // Empty scene: infinite distance, no box.
        let empty = scene_with(vec![]);
        assert_eq!(empty.sdf(Vec3::ZERO), (f32::INFINITY, None));
    }

    #[test]
    fn sphere_tracing_hits_known_box() {
        let scene = scene_with(vec![Box3::new(Vec3::ZERO, Vec3::ONE, Rgb::ONE)]);
        let hit = scene
            .trace(Vec3::new(-5.0, 0.0, 0.0), Vec3::X, 100.0)
            .expect("ray toward the box must hit");
        assert!((hit.distance - 4.0).abs() < 0.01, "distance {}", hit.distance);
        assert!((hit.point.x + 1.0).abs() < 0.01);
        assert!(hit.normal.dot(Vec3::new(-1.0, 0.0, 0.0)) > 0.99);
        assert_eq!(hit.box_index, 0);

        // Diagonal ray onto the top face.
        let hit = scene
            .trace(
                Vec3::new(0.0, 5.0, 0.0),
                Vec3::new(0.2, -1.0, 0.0),
                100.0,
            )
            .expect("downward ray must hit the top face");
        assert!((hit.point.y - 1.0).abs() < 0.02);
        assert!(hit.normal.y > 0.99);
    }

    #[test]
    fn sphere_tracing_miss_returns_none() {
        let scene = scene_with(vec![Box3::new(Vec3::ZERO, Vec3::ONE, Rgb::ONE)]);
        // Passes 4 m above the box.
        assert!(scene
            .trace(Vec3::new(-5.0, 5.0, 0.0), Vec3::X, 100.0)
            .is_none());
        // Points away from the box.
        assert!(scene
            .trace(Vec3::new(-5.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), 100.0)
            .is_none());
        // Box exists but beyond max_distance.
        assert!(scene
            .trace(Vec3::new(-5.0, 0.0, 0.0), Vec3::X, 2.0)
            .is_none());
        // Empty scene never hits.
        assert!(scene_with(vec![])
            .trace(Vec3::ZERO, Vec3::X, 100.0)
            .is_none());
    }

    #[test]
    fn shadow_visibility_blocked_and_unblocked() {
        // Floor with a wall standing on it; sun straight overhead would be
        // unblocked, so tilt the sun toward +x: the wall then shadows the
        // floor on its -x side.
        let floor = Box3::new(Vec3::new(0.0, -0.5, 0.0), Vec3::new(10.0, 0.5, 10.0), Rgb::ONE);
        let wall = Box3::new(Vec3::new(2.0, 2.0, 0.0), Vec3::new(0.25, 2.0, 5.0), Rgb::ONE);
        let mut scene = scene_with(vec![floor, wall]);
        scene.light = DirectionalLight::new(Vec3::new(1.0, 1.0, 0.0), Rgb::ONE);

        // Floor point in the wall's shadow (sun comes from +x/up).
        let shadowed = scene.shadow_visibility(Vec3::new(0.0, 0.0, 0.0), Vec3::Y);
        assert_eq!(shadowed, 0.0);
        // Floor point on the sun side of the wall.
        let lit = scene.shadow_visibility(Vec3::new(5.0, 0.0, 0.0), Vec3::Y);
        assert_eq!(lit, 1.0);
        // Back-facing surface is never lit.
        assert_eq!(
            scene.shadow_visibility(Vec3::new(5.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0)),
            0.0
        );
        // Soft version agrees in umbra / full light.
        assert!(scene.sun_visibility_soft(Vec3::new(0.0, 0.0, 0.0), Vec3::Y) < 0.05);
        assert!(scene.sun_visibility_soft(Vec3::new(5.0, 0.0, 0.0), Vec3::Y) > 0.95);
    }
}
