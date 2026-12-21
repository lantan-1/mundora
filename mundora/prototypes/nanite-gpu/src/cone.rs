//! Offline cone construction for single-sided triangles.
use crate::cull::{dot, length, sub};

fn cross([x, y, z]: [f32; 3], [a, b, c]: [f32; 3]) -> [f32; 3] {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}

fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let len = length(v);
    (len > 0.0 && len.is_finite()).then(|| v.map(|x| x / len))
}

/// Matches normalize(unpack4x8snorm(packed).xyz) for nonzero axes.
pub fn decode(packed: u32) -> [f32; 3] {
    let [x, y, z, _] = packed.to_le_bytes();
    unit([x, y, z].map(|b| (b as i8 as f32 / 127.0).max(-1.0))).unwrap_or_default()
}

pub fn build(vertices: &[[f32; 3]], triangles: &[[u32; 3]]) -> (u32, f32) {
    const DISABLED: (u32, f32) = (0, 1.0);
    let mut sum = [0.0; 3];
    let mut normals = Vec::with_capacity(triangles.len());
    for tri in triangles {
        let [a, b, c] = tri.map(|i| vertices[i as usize]);
        let Some(n) = unit(cross(sub(b, a), sub(c, a))) else {
            // An unreliable face normal cannot certify a backfacing cluster.
            return DISABLED;
        };
        sum = std::array::from_fn(|i| sum[i] + n[i]);
        normals.push(n);
    }
    let Some(axis) = unit(sum) else {
        return DISABLED;
    };
    let [x, y, z] = axis.map(|v| (v * 127.0).round() as i8 as u8);
    let packed = u32::from_le_bytes([x, y, z, 0]);
    // Measure after quantization so packing cannot narrow the cone.
    let axis = decode(packed);
    let mut sin = 0.0f32;
    for n in normals {
        if dot(axis, n) <= 0.0 {
            return DISABLED;
        }
        sin = sin.max(length(cross(axis, n)));
    }
    (packed, (sin + 1e-5).min(1.0))
}
