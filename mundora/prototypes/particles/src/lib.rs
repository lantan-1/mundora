#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod emitter;
pub mod station;
pub use emitter::{Emitter, Shape, Spawn};

pub const UPDATE_WGSL: &str = include_str!("update.wgsl");
pub const WORKGROUP_SIZE: u32 = 64;

pub type Vec3 = [f32; 3];
pub type Color = [f32; 4];

/// One storage slot. Zero-initialization gives a dead particle.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Particle {
    pub position: Vec3,
    pub age: f32,
    pub velocity: Vec3,
    pub lifetime: f32,
    pub color: Color,
    pub size: f32,
    pub phase: f32,
    pub reserved: [f32; 2],
}

/// Uniform shared by one emitter's entire particle pool.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Update {
    pub gravity: Vec3,
    pub drag: f32,
    pub turbulence: f32,
    pub frequency: f32,
    pub ground_y: f32,
    /// Negative disables collision, otherwise use 0..=1.
    pub restitution: f32,
    pub sizes: [f32; 3],
    pub dt: f32,
    pub colors: [Color; 3],
}

impl Default for Update {
    fn default() -> Self {
        Self {
            gravity: [0., -9.81, 0.],
            drag: 0.,
            turbulence: 0.,
            frequency: 1.,
            ground_y: 0.,
            restitution: -1.,
            sizes: [1.; 3],
            dt: 1. / 60.,
            colors: [[1.; 4]; 3],
        }
    }
}

fn pack<const N: usize>(fields: &[&[f32]]) -> [u8; N] {
    let mut bytes = [0; N];
    let mut offset = 0;
    for &field in fields {
        for value in field {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            offset += 4;
        }
    }
    assert_eq!(offset, N);
    bytes
}

impl Particle {
    pub fn alive(&self) -> bool {
        self.age < self.lifetime
    }

    pub fn to_le_bytes(&self) -> [u8; 64] {
        pack(&[
            &self.position,
            &[self.age],
            &self.velocity,
            &[self.lifetime],
            &self.color,
            &[self.size, self.phase],
            &self.reserved,
        ])
    }

    /// Decode one slot after a storage-buffer readback.
    pub fn from_le_bytes(bytes: &[u8; 64]) -> Self {
        let mut values = bytes.as_chunks::<4>().0.iter().map(|v| f32::from_le_bytes(*v));
        let mut next = || values.next().unwrap();
        Self {
            position: std::array::from_fn(|_| next()),
            age: next(),
            velocity: std::array::from_fn(|_| next()),
            lifetime: next(),
            color: std::array::from_fn(|_| next()),
            size: next(),
            phase: next(),
            reserved: [next(), next()],
        }
    }
}

impl Update {
    pub fn to_le_bytes(&self) -> [u8; 96] {
        pack(&[
            &self.gravity,
            &[self.drag, self.turbulence, self.frequency, self.ground_y, self.restitution],
            &self.sizes,
            &[self.dt],
            self.colors.as_flattened(),
        ])
    }

    /// Linear keys at normalized ages 0, 0.5 and 1.
    pub fn sample(&self, t: f32) -> (Color, f32) {
        let x = t.clamp(0., 1.) * 2.;
        let i = usize::from(x >= 1.);
        let u = x - i as f32;
        let lerp = |a: f32, b: f32| a + (b - a) * u;
        let color = std::array::from_fn(|c| lerp(self.colors[i][c], self.colors[i + 1][c]));
        (color, lerp(self.sizes[i], self.sizes[i + 1]))
    }

    /// In-place CPU counterpart of the compute entry point.
    pub fn apply(&self, slots: &mut [Particle]) {
        let dt = self.dt;
        assert!(dt.is_finite() && dt >= 0.);
        if dt == 0. {
            return;
        }
        for p in slots.iter_mut().filter(|p| p.alive()) {
            p.age = (p.age + dt).min(p.lifetime);
            if !p.alive() {
                continue;
            }

            // Read all three components before moving the particle.
            let [x, y, z] = p.position;
            let time = p.phase + p.age;
            let noise = [
                wave(y * self.frequency + time),
                wave(z * self.frequency + time * 1.37),
                wave(x * self.frequency + time * 1.73),
            ];
            for (i, n) in noise.into_iter().enumerate() {
                let a = self.gravity[i] + self.turbulence * n;
                p.velocity[i] = (p.velocity[i] + a * dt) / (1. + self.drag * dt);
                p.position[i] += p.velocity[i] * dt;
            }
            if self.restitution >= 0. && p.position[1] <= self.ground_y {
                p.position[1] = self.ground_y;
                if p.velocity[1] < 0. {
                    p.velocity[1] *= -self.restitution;
                }
            }
            (p.color, p.size) = self.sample(p.age / p.lifetime);
        }
    }
}

// Smooth periodic triangle wave. floor gives WGSL fract semantics even for x < 0.
fn wave(x: f32) -> f32 {
    let t = 4. * ((x - x.floor()) - 0.5).abs() - 1.;
    t * (1.5 - 0.5 * t * t)
}

/// Live indices, back to front along the camera's world-space forward vector.
/// Equal depths retain slot order. Neither clipping nor sorting moves particles.
pub fn depth_indices(slots: &[Particle], eye: Vec3, forward: Vec3) -> Vec<u32> {
    assert!(slots.len() <= u32::MAX as usize);
    let mut keys = Vec::new();
    for (i, p) in slots.iter().enumerate().filter(|(_, p)| p.alive()) {
        let depth: f32 = (0..3).map(|j| (p.position[j] - eye[j]) * forward[j]).sum();
        keys.push((depth, i as u32));
    }
    keys.sort_unstable_by(|(a, i), (b, j)| b.total_cmp(a).then(i.cmp(j)));
    keys.into_iter().map(|(_, i)| i).collect()
}
