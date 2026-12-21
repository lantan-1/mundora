use crate::{Particle, Update, Vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default)]
pub enum Shape {
    #[default]
    Point,
    Sphere { radius: f32 },
    Box { half_extents: Vec3 },
    /// Apex at the origin, base centered at +Y * height.
    Cone { radius: f32, height: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Spawn {
    pub rate: f32,
    pub origin: Vec3,
    pub shape: Shape,
    pub lifetime: [f32; 2],
    pub velocity_min: Vec3,
    pub velocity_max: Vec3,
}

impl Default for Spawn {
    fn default() -> Self {
        Self {
            rate: 0.,
            origin: [0.; 3],
            shape: Shape::Point,
            lifetime: [1.; 2],
            velocity_min: [0.; 3],
            velocity_max: [0.; 3],
        }
    }
}

#[derive(Clone, Debug)]
struct Rng(u64);

impl Rng {
    // SplitMix64, using 24 high bits for an exactly representable sample in [0, 1).
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((x ^ (x >> 31)) >> 40) as f32 / 16777216.
    }

    fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    // Uniform volume. The radial/height CDFs are cubic, the disk CDF is quadratic.
    fn offset(&mut self, shape: Shape) -> Vec3 {
        match shape {
            Shape::Point => [0.; 3],
            Shape::Box { half_extents } => half_extents.map(|h| self.between(-h, h)),
            Shape::Sphere { radius } => {
                let r = radius * self.unit().cbrt();
                let y = self.between(-1., 1.);
                let radial = r * (1. - y * y).sqrt();
                let (s, c) = (TAU * self.unit()).sin_cos();
                [radial * c, r * y, radial * s]
            }
            Shape::Cone { radius, height } => {
                let t = self.unit().cbrt();
                let radial = radius * t * self.unit().sqrt();
                let (s, c) = (TAU * self.unit()).sin_cos();
                [radial * c, height * t, radial * s]
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Emitter {
    pub spawn: Spawn,
    rng: Rng,
    carry: f64,
}

impl Emitter {
    pub fn new(spawn: Spawn, seed: u64) -> Self {
        Self {
            spawn,
            rng: Rng(seed),
            carry: 0.,
        }
    }

    /// Update first, then reuse expired slots at age zero. Returns actual births.
    pub fn step(&mut self, slots: &mut [Particle], params: &Update, burst: u32) -> u32 {
        params.apply(slots);
        self.emit(slots, params, burst)
    }

    /// Spawn only, for use after a separate CPU or GPU update. Overflow is dropped.
    pub fn emit(&mut self, slots: &mut [Particle], params: &Update, burst: u32) -> u32 {
        let s = &self.spawn;
        let [lo, hi] = s.lifetime;
        assert!(lo > 0. && lo <= hi && hi.is_finite());
        assert!(s.rate.is_finite() && s.rate >= 0.);
        assert!(params.dt.is_finite() && params.dt >= 0.);
        // Round the step quota at the input precision (100 * 0.01 = 1),
        // then retain fractional births in a wider accumulator.
        let quota = s.rate * params.dt;
        assert!(quota.is_finite());
        let total = self.carry + f64::from(quota);
        self.carry = total.fract();
        let count = (total as u32).saturating_add(burst);
        let mut emitted = 0;
        for p in slots.iter_mut().filter(|p| !p.alive()).take(count as usize) {
            let offset = self.rng.offset(s.shape);
            *p = Particle {
                position: std::array::from_fn(|i| s.origin[i] + offset[i]),
                velocity: std::array::from_fn(|i| {
                    self.rng.between(s.velocity_min[i], s.velocity_max[i])
                }),
                lifetime: self.rng.between(lo, hi),
                phase: self.rng.unit(),
                color: params.colors[0],
                size: params.sizes[0],
                ..Particle::default()
            };
            emitted += 1;
        }
        emitted
    }
}
