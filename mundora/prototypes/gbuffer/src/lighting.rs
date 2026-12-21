use super::{Surface, Vec3, dot, unit};
use std::array::from_fn;
use std::f32::consts::PI;

pub const MAX_POINTS: usize = 64;

#[derive(Clone, Copy, Debug)]
pub struct DirectionalLight {
    /// From surface towards the light.
    pub direction: Vec3,
    pub radiance: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct PointLight {
    pub position: Vec3,
    /// Linear RGB intensity before inverse-square falloff.
    pub intensity: Vec3,
}

/// Column-major inverse view-projection, top-left origin, WebGPU device Z.
pub fn world_position(uv: [f32; 2], depth: f32, inv_vp: &[[f32; 4]; 4]) -> Option<Vec3> {
    let [u, v] = uv;
    let component = |i: usize| {
        inv_vp[0][i] * (2.0 * u - 1.0)
            + inv_vp[1][i] * (1.0 - 2.0 * v)
            + inv_vp[2][i] * depth
            + inv_vp[3][i]
    };
    let w = component(3);
    (w > 1e-8).then(|| from_fn(|i| component(i) / w))
}

fn schlick(f0: f32, cosine: f32) -> f32 {
    f0 + (1.0 - f0) * (1.0 - cosine.clamp(0.0, 1.0)).powi(5)
}

/// Direct response to unit white radiance, including N·L. Inputs N, V, L
/// are unit vectors pointing away from the surface.
pub fn response(s: &Surface, v: Vec3, l: Vec3) -> Vec3 {
    let nv = dot(s.normal, v);
    let nl = dot(s.normal, l);
    if nv <= 0.0 || nl <= 0.0 {
        return [0.0; 3];
    }
    let h = unit(from_fn(|i| v[i] + l[i]));
    let nh = dot(s.normal, h).clamp(0.0, 1.0);
    let vh = dot(v, h);
    let r = s.roughness.clamp(0.05, 1.0);
    let a2 = r.powi(4);
    // Keeping a² separate avoids cancellation at the specular peak.
    let d = a2 / (PI * ((1.0 - nh * nh) + a2 * nh * nh).powi(2));
    let k = (r + 1.0).powi(2) / 8.0;
    // Schlick-GGX G / (4 N·V N·L) with both cosine factors cancelled.
    let smith = |x: f32| x * (1.0 - k) + k;
    let spec = d / (4.0 * smith(nv) * smith(nl));
    s.albedo.map(|base| {
        let f0 = 0.04 + (base - 0.04) * s.metallic;
        let transmission = (1.0 - schlick(f0, nl)) * (1.0 - schlick(f0, nv));
        let diffuse = (1.0 - s.metallic) * transmission * base / PI;
        (diffuse + spec * schlick(f0, vh)) * nl
    })
}

/// Linear HDR with unit shadow visibility, as in the WGSL placeholder.
pub fn shade(
    s: &Surface,
    world: Vec3,
    eye: Vec3,
    sun: DirectionalLight,
    points: &[PointLight],
) -> Vec3 {
    let delta = |p: Vec3| from_fn(|i| p[i] - world[i]);
    let v = unit(delta(eye));
    let direct = response(s, v, unit(sun.direction));
    let mut color: Vec3 = from_fn(|i| direct[i] * sun.radiance[i]);
    for light in points.iter().take(MAX_POINTS) {
        let to_light = delta(light.position);
        let dist2 = dot(to_light, to_light);
        if dist2 <= 1e-8 {
            continue;
        }
        let weight = response(s, v, unit(to_light));
        for i in 0..3 {
            color[i] += weight[i] * light.intensity[i] / dist2.max(0.01);
        }
    }
    color
}
