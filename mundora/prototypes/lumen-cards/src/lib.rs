//! Paged, diffuse Surface Cache for metre-scale AABBs.
//!
//! ```
//! use lumen_cards::{Scene, Settings, SurfaceCache, Vec3};
//! let cache = SurfaceCache::capture(&Scene::default(), Settings::default()).unwrap();
//! assert!(cache.pages().is_empty());
//! assert_eq!(cache.sample_indirect(Vec3::ZERO, Vec3::Z), Vec3::ZERO);
//! ```

mod atlas;
mod cards;
mod math;
mod scene;

pub use atlas::{Rect, Shelf, Texel};
pub use cards::{Card, MeshCards};
pub use math::Vec3;
pub use scene::{Aabb, DirectionalLight, Scene};

use atlas::Atlas;
use std::f32::consts::FRAC_1_PI;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub page_side: usize,
    pub texels_per_meter: f32,
    pub bounce_rays: usize,
    /// Maximum travel distance in metres for both shadow and bounce rays.
    pub trace_limit: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            page_side: 64,
            texels_per_meter: 4.0,
            bounce_rays: 64,
            trace_limit: 100.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureError {
    InvalidSettings,
    InvalidObject,
    InvalidLight,
    /// Empty rectangle or a single card too large for a page.
    InvalidRect,
}

pub struct SurfaceCache {
    meshes: Vec<MeshCards>,
    atlas: Atlas,
    density: f32,
}

// A sunflower disk lifted onto the hemisphere has cosine-weighted density.
// Precompute in card space so all texels use the same deterministic quadrature.
fn hemisphere(count: usize) -> Result<Vec<Vec3>, CaptureError> {
    let golden_angle = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    let mut rays = Vec::new();
    rays.try_reserve_exact(count).map_err(|_| CaptureError::InvalidSettings)?;
    for i in 0..count {
        let r2 = (i as f32 + 0.5) / count as f32;
        let (sin, cos) = (i as f32 * golden_angle).sin_cos();
        rays.push(Vec3::new(r2.sqrt() * cos, r2.sqrt() * sin, (1.0 - r2).sqrt()));
    }
    Ok(rays)
}

impl SurfaceCache {
    /// Capture all surfaces, then gather one diffuse bounce from direct light only.
    pub fn capture(scene: &Scene, settings: Settings) -> Result<Self, CaptureError> {
        let Settings {
            page_side,
            texels_per_meter,
            bounce_rays,
            trace_limit,
        } = settings;
        if page_side == 0
            || bounce_rays == 0
            || !texels_per_meter.is_finite()
            || texels_per_meter <= 0.0
            || !trace_limit.is_finite()
            || trace_limit <= 0.0
        {
            return Err(CaptureError::InvalidSettings);
        }
        let mut lights = scene.lights.clone();
        for light in &mut lights {
            light.to_light = light.to_light.normalized();
            if !light.irradiance.nonnegative()
                || light.to_light == Vec3::ZERO
                || !light.to_light.finite()
            {
                return Err(CaptureError::InvalidLight);
            }
        }

        let mut shelf = Shelf::new(page_side);
        let mut meshes = Vec::with_capacity(scene.objects.len());
        for object in &scene.objects {
            if !object.valid() {
                return Err(CaptureError::InvalidObject);
            }
            meshes.push(MeshCards::build(object, texels_per_meter, &mut shelf)?);
        }
        let mut cache = Self {
            meshes,
            atlas: Atlas::new(page_side, shelf.page_count())?,
            density: texels_per_meter,
        };
        cache.capture_direct(scene, &lights, trace_limit);
        if !lights.is_empty() && !cache.meshes.is_empty() {
            cache.gather_bounce(scene, &hemisphere(bounce_rays)?, trace_limit);
        }
        Ok(cache)
    }

    fn capture_direct(&mut self, scene: &Scene, lights: &[DirectionalLight], limit: f32) {
        // A sample just outside the face can still be buried in a different
        // box. Leave those texels black in both lighting channels.
        for (owner, mesh) in self.meshes.iter().enumerate() {
            let albedo = scene.objects[owner].albedo;
            for card in &mesh.faces {
                for (x, y, origin) in card.ray_origins() {
                    if scene.sdf(origin) <= 0.0 {
                        continue;
                    }
                    let mut irradiance = Vec3::ZERO;
                    for light in lights {
                        let dir = light.to_light;
                        let cosine = card.normal.dot(dir);
                        if cosine > 0.0 && scene.trace(owner, origin, dir, limit).is_none() {
                            irradiance = irradiance + light.irradiance * cosine;
                        }
                    }
                    let texel = self.atlas.texel_mut(card.rect, x, y);
                    texel.albedo = albedo;
                    texel.direct = albedo * irradiance;
                }
            }
        }
    }

    fn gather_bounce(&mut self, scene: &Scene, rays: &[Vec3], limit: f32) {
        // Fetch only direct radiosity. Source and target may share a page.
        let inv_count = 1.0 / rays.len() as f32;
        for (owner, mesh) in self.meshes.iter().enumerate() {
            for card in &mesh.faces {
                for (x, y, origin) in card.ray_origins() {
                    let albedo = self.atlas.texel(card.rect, x, y).albedo;
                    if albedo == Vec3::ZERO {
                        continue;
                    }
                    let mut sum = Vec3::ZERO;
                    for ray in rays {
                        let dir = card.u * ray.x + card.v * ray.y + card.normal * ray.z;
                        if let Some((id, hit)) = scene.trace(owner, origin, dir, limit) {
                            let source = self.meshes[id].hit_face(hit);
                            let (uv, _) = source.project(hit);
                            sum = sum + self.atlas.bilinear(source.rect, uv, |t| t.direct);
                        }
                    }
                    self.atlas.texel_mut(card.rect, x, y).indirect = albedo * sum * inv_count;
                }
            }
        }
    }

    /// Same order as the boxes in the captured scene.
    pub fn meshes(&self) -> &[MeshCards] {
        &self.meshes
    }

    /// Row-major pages, indexed by Rect::page.
    pub fn pages(&self) -> &[Vec<Texel>] {
        &self.atlas.pages
    }

    pub fn page_side(&self) -> usize {
        self.atlas.side
    }

    /// Outgoing indirect radiance, including receiver albedo, excluding direct light.
    /// The third linear interpolation axis is distance to the card plane.
    pub fn sample_indirect(&self, point: Vec3, normal: Vec3) -> Vec3 {
        let n = normal.normalized();
        let mut sum = Vec3::ZERO;
        let mut weight = 0.0_f32;
        for card in self.meshes.iter().flat_map(|m| &m.faces) {
            let facing = n.dot(card.normal).max(0.0);
            if facing == 0.0 {
                continue;
            }
            let (uv, depth) = card.project(point);
            // Fade beyond the projected rectangle over one world-space texel.
            let edge = |t: f32, half: f32| {
                let outside = ((2.0 * t - 1.0).abs() - 1.0).max(0.0) * half;
                (1.0 - outside * self.density).max(0.0)
            };
            let w = facing * facing
                * (1.0 - depth.abs() * self.density).max(0.0)
                * edge(uv[0], card.half_extent[0])
                * edge(uv[1], card.half_extent[1]);
            if w > 0.0 {
                sum = sum + self.atlas.bilinear(card.rect, uv, |t| t.indirect) * w;
                weight += w;
            }
        }
        // Missing support contributes black instead of amplifying tiny weights.
        sum * (FRAC_1_PI / weight.max(1.0))
    }
}

/// A white floor at z = 0 and a red wall at x = 0. Grazing white light
/// illuminates only the wall, isolating the indirect signal on the floor.
pub fn red_wall_scene() -> Scene {
    Scene {
        objects: vec![
            Aabb {
                center: Vec3::new(2.0, 0.0, -0.1),
                half: Vec3::new(2.0, 2.0, 0.1),
                albedo: Vec3::splat(0.8),
            },
            Aabb {
                center: Vec3::new(-0.1, 0.0, 1.5),
                half: Vec3::new(0.1, 2.0, 1.5),
                albedo: Vec3::new(0.9, 0.06, 0.04),
            },
        ],
        lights: vec![DirectionalLight {
            to_light: Vec3::X,
            irradiance: Vec3::splat(std::f32::consts::PI),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn two_parallel_cards_interpolate_eight_texels() {
        let slab = |z: f32| Aabb {
            center: Vec3::new(0.0, 0.0, z - 0.125),
            half: Vec3::new(1.0, 1.0, 0.125),
            albedo: Vec3::ONE,
        };
        let scene = Scene {
            objects: vec![slab(0.0), slab(1.0)],
            lights: vec![],
        };
        let settings = Settings {
            texels_per_meter: 1.0,
            page_side: 2,
            ..Settings::default()
        };
        let mut cache = SurfaceCache::capture(&scene, settings).unwrap();
        for (z, mesh) in cache.meshes.iter().enumerate() {
            let r = mesh.faces[4].rect;
            for y in 0..2 {
                for x in 0..2 {
                    let value = Vec3::new(x as f32, y as f32, z as f32);
                    cache.atlas.texel_mut(r, x, y).indirect = value * PI;
                }
            }
        }
        // Texel centers lie at ±0.5 on each tangent axis and 0, 1 in depth.
        let p = Vec3::new(-0.25, 0.125, 0.75);
        let result = cache.sample_indirect(p, Vec3::Z * 2.0);
        assert!((result - Vec3::new(0.25, 0.625, 0.75)).length() < 1e-6);
    }

    #[test]
    fn filtering_a_single_texel_never_reads_its_neighbors() {
        let mut atlas = Atlas::new(3, 1).unwrap();
        let r = Rect { page: 0, x: 1, y: 1, width: 1, height: 1 };
        atlas.texel_mut(r, 0, 0).direct = Vec3::Y;
        for uv in [[0.0, 0.0], [1.0, 1.0], [-0.01, 1.01]] {
            assert_eq!(atlas.bilinear(r, uv, |t| t.direct), Vec3::Y);
        }
    }
}
