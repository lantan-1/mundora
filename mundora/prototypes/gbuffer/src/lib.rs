#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod lighting;
pub use lighting::*;

pub const GEOMETRY_WGSL: &str = include_str!("../shaders/geometry.wgsl");
pub const LIGHTING_WGSL: &str = include_str!("../shaders/lighting.wgsl");

pub type Vec3 = [f32; 3];

/// Linear base color, world normal, previous UV minus current UV, device depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub albedo: Vec3,
    pub roughness: f32,
    pub normal: Vec3,
    pub metallic: f32,
    pub velocity: [f32; 2],
    pub depth: f32,
}

/// One texel across the three attachments. Zero clear denotes sky.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GBuffer {
    pub rt0: [u8; 4],  // Rgba8Unorm
    pub rt1: u32,      // Rgb10a2Unorm, R in the least significant bits
    pub rt2: [f32; 4], // Rgba32Float
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: Vec3) -> Vec3 {
    let len = dot(v, v).max(1e-20).sqrt();
    v.map(|x| x / len)
}

// At the fold, zero must have a positive sign, including negative zero.
fn fold(x: f32, y: f32) -> f32 {
    (1.0 - y.abs()) * if x < 0.0 { -1.0 } else { 1.0 }
}

/// Octahedral projection to [0, 1]². A missing normal falls back to +Z.
pub fn oct_encode([x, y, z]: Vec3) -> [f32; 2] {
    let sum = x.abs() + y.abs() + z.abs();
    if sum < 1e-10 {
        return [0.5; 2];
    }
    let (x, y) = (x / sum, y / sum);
    let xy = if z < 0.0 {
        [fold(x, y), fold(y, x)]
    } else {
        [x, y]
    };
    xy.map(|c| c * 0.5 + 0.5)
}

pub fn oct_decode(uv: [f32; 2]) -> Vec3 {
    let [x, y] = uv.map(|c| c * 2.0 - 1.0);
    let z = 1.0 - x.abs() - y.abs();
    unit(if z < 0.0 {
        [fold(x, y), fold(y, x), z]
    } else {
        [x, y, z]
    })
}

pub fn pack(s: Surface) -> GBuffer {
    let [r, g, b] = s.albedo;
    let [x, y] = oct_encode(s.normal);
    let q10 = |c: f32| (c.clamp(0.0, 1.0) * 1023.0).round() as u32;
    GBuffer {
        rt0: [r, g, b, s.roughness].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8),
        rt1: q10(x) | (q10(y) << 10) | (q10(s.metallic) << 20),
        rt2: [s.velocity[0], s.velocity[1], s.depth, 1.0],
    }
}

pub fn unpack(texel: GBuffer) -> Option<Surface> {
    let [vx, vy, depth, covered] = texel.rt2;
    if covered < 0.5 {
        return None;
    }
    let [r, g, b, roughness] = texel.rt0.map(|c| f32::from(c) / 255.0);
    let channel = |shift: u32| ((texel.rt1 >> shift) & 1023) as f32 / 1023.0;
    Some(Surface {
        albedo: [r, g, b],
        roughness,
        normal: oct_decode([channel(0), channel(10)]),
        metallic: channel(20),
        velocity: [vx, vy],
        depth,
    })
}
