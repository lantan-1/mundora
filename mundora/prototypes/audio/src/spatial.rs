use std::f32::consts::{FRAC_PI_4, TAU};

pub type Vec3 = [f32; 3];

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: Vec3) -> Vec3 {
    let len = dot(v, v).sqrt();
    if len == 0.0 {
        [0.0; 3]
    } else {
        v.map(|x| x / len)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Curve {
    InverseSquare,
    Linear,
    Logarithmic,
}

#[derive(Clone, Copy, Debug)]
pub struct Attenuation {
    pub near: f32,
    pub far: f32,
    pub curve: Curve,
}

impl Attenuation {
    /// Linear amplitude. Fade the inverse-square tail over the final 10% of the range.
    pub fn gain(self, distance: f32) -> f32 {
        assert!(self.near > 0.0 && self.far > self.near);
        if distance <= self.near {
            return 1.0;
        }
        if distance >= self.far {
            return 0.0;
        }
        let t = (distance - self.near) / (self.far - self.near);
        match self.curve {
            Curve::InverseSquare => (self.near / distance).powi(2) * ((1.0 - t) * 10.0).min(1.0),
            Curve::Linear => 1.0 - t,
            Curve::Logarithmic => (self.far / distance).ln() / (self.far / self.near).ln(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub position: Vec3,
    pub velocity: Vec3,
    pub right: Vec3,
}

impl Default for Listener {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            velocity: [0.0; 3],
            right: [1.0, 0.0, 0.0],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub position: Vec3,
    pub velocity: Vec3,
    pub gain: f32,
    pub attenuation: Attenuation,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            velocity: [0.0; 3],
            gain: 1.0,
            attenuation: Attenuation {
                near: 1.0,
                far: 50.0,
                curve: Curve::Linear,
            },
        }
    }
}

pub fn equal_power(pan: f32) -> [f32; 2] {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    let (right, left) = angle.sin_cos();
    [left.max(0.0), right]
}

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    /// Slab intersection restricted to the path from listener to source, including both ends.
    pub fn intersects_segment(self, start: Vec3, end: Vec3) -> bool {
        let (mut entry, mut exit) = (0.0_f32, 1.0_f32);
        for i in 0..3 {
            let delta = end[i] - start[i];
            if delta == 0.0 {
                if start[i] < self.min[i] || start[i] > self.max[i] {
                    return false;
                }
                continue;
            }
            let a = (self.min[i] - start[i]) / delta;
            let b = (self.max[i] - start[i]) / delta;
            entry = entry.max(a.min(b));
            exit = exit.min(a.max(b));
            if entry > exit {
                return false;
            }
        }
        true
    }

    fn depth(self, point: Vec3) -> f32 {
        (0..3)
            .map(|i| (point[i] - self.min[i]).min(self.max[i] - point[i]))
            .fold(f32::INFINITY, f32::min)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Occluder {
    pub bounds: Aabb,
    pub cutoff_hz: f32,
    pub transmission: f32,
}

/// Coefficient for y += alpha * (x - y).
pub fn low_pass_alpha(cutoff_hz: f32, sample_rate: u32) -> f32 {
    assert!(sample_rate > 0);
    -(-TAU * cutoff_hz.max(0.0) / sample_rate as f32).exp_m1()
}

#[derive(Clone, Copy, Debug)]
pub struct SpatialParams {
    pub gains: [f32; 2],
    pub pitch: f32,
    pub alpha: f32,
}

impl Source {
    pub fn spatialize(
        self,
        listener: Listener,
        walls: &[Occluder],
        sample_rate: u32,
    ) -> SpatialParams {
        let offset = std::array::from_fn(|i| self.position[i] - listener.position[i]);
        let dir = unit(offset);
        let pan = dot(dir, unit(listener.right));
        let mut gain = self.gain * self.attenuation.gain(dot(offset, offset).sqrt());
        let mut alpha = 1.0_f32;
        for wall in walls {
            if wall.bounds.intersects_segment(listener.position, self.position) {
                gain *= wall.transmission.clamp(0.0, 1.0);
                alpha = alpha.min(low_pass_alpha(wall.cutoff_hz, sample_rate));
            }
        }
        // Positive radial velocity points from listener towards source.
        let speed = |v| (343.0 + dot(v, dir)).max(1.0);
        SpatialParams {
            gains: equal_power(pan).map(|g| g * gain),
            pitch: (speed(listener.velocity) / speed(self.velocity)).clamp(0.5, 2.0),
            alpha,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Reverb {
    pub wet: f32,
    /// Seconds for the feedback amplitude to fall by 60 dB.
    pub rt60: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub bounds: Aabb,
    pub fade_m: f32,
    pub reverb: Reverb,
}

pub fn blend_zones(position: Vec3, zones: &[Zone]) -> Reverb {
    let mut sum = Reverb::default();
    let mut weight = 0.0;
    for zone in zones {
        let depth = zone.bounds.depth(position);
        if depth < 0.0 {
            continue;
        }
        let w = if zone.fade_m > 0.0 {
            (depth / zone.fade_m).min(1.0)
        } else {
            1.0
        };
        sum.wet += w * zone.reverb.wet.clamp(0.0, 1.0);
        sum.rt60 += w * zone.reverb.rt60.max(0.0);
        weight += w;
    }
    if weight > 0.0 {
        sum.wet /= weight.max(1.0);
        sum.rt60 /= weight;
    }
    sum
}
