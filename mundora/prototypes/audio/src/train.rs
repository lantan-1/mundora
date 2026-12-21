//! Seeded mono stems and a moving-source station scene.
use crate::{
    low_pass_alpha, Aabb, Attenuation, Curve, Listener, Mixer, Occluder, Reverb, Source, Voice, Zone,
};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Train {
    pub seed: u32,
    pub stop_s: f32,
    pub approach_mps: f32,
    pub wind_gain: f32,
    pub brake_gain: f32,
    pub brake_hz: f32,
    pub chime_gain: f32,
    pub notes_hz: [f32; 2],
}

impl Default for Train {
    fn default() -> Self {
        Self {
            seed: 42,
            stop_s: 5.5,
            approach_mps: 10.0,
            wind_gain: 1.6,
            brake_gain: 0.24,
            brake_hz: 1280.0,
            chime_gain: 0.48,
            notes_hz: [659.25, 880.0],
        }
    }
}

pub struct Stems {
    pub wind: Vec<f32>,
    pub brake: Vec<f32>,
    pub chime: Vec<f32>,
}

fn ramp(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

fn noise(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state as i32) as f32 / 2147483648.0
}

impl Train {
    pub fn synthesize(self, rate: u32) -> Stems {
        assert!(rate > 0 && self.stop_s > 0.0);
        let n = ((self.stop_s + 2.5) * rate as f32).round() as usize;
        let mut stems = Stems {
            wind: Vec::with_capacity(n),
            brake: Vec::with_capacity(n),
            chime: Vec::with_capacity(n),
        };
        let mut seed = self.seed.max(1);
        let (mut rumble, mut dc, mut hiss, mut phase) = (0.0, 0.0, 0.0, 0.0);
        let high_pass = low_pass_alpha(55.0, rate);
        let air = low_pass_alpha(3400.0, rate);
        for i in 0..n {
            let t = i as f32 / rate as f32;
            let speed = ramp(1.0 - t / self.stop_s);
            let wind = noise(&mut seed);
            rumble += low_pass_alpha(260.0 + 950.0 * speed, rate) * (wind - rumble);
            dc += high_pass * (rumble - dc);
            let gust = 0.86 + 0.14 * (TAU * 1.3 * t).sin();
            let wind_env = ramp(t / 0.35) * speed.sqrt() * gust;
            stems.wind.push(self.wind_gain * wind_env * (rumble - dc));

            let friction = noise(&mut seed);
            hiss += air * (friction - hiss);
            let hz = self.brake_hz * (0.78 + 0.6 * speed + 0.012 * (TAU * 6.3 * t).sin());
            phase = (phase + TAU * hz / rate as f32) % TAU;
            let squeal = phase.sin() + 0.25 * (2.0 * phase).sin();
            let pressure = ramp((0.63 - speed) / 0.32) * ramp((self.stop_s - t) / 0.32);
            stems.brake.push(self.brake_gain * pressure * (squeal + 0.38 * (friction - hiss)));

            let mut bell = 0.0;
            for (note, hz) in self.notes_hz.iter().enumerate() {
                let age = t - self.stop_s - 0.22 - note as f32 * 0.36;
                if age >= 0.0 {
                    let angle = TAU * hz * age;
                    let env = ramp(age / 0.009) * (-3.9 * age).exp();
                    let partials = 0.22 * (2.01 * angle).sin() + 0.08 * (3.0 * angle).sin();
                    bell += env * (angle.sin() + partials);
                }
            }
            stems.chime.push(self.chime_gain * bell * ramp((self.stop_s + 2.5 - t) / 0.1));
        }
        stems
    }

    /// Constant deceleration to x = 4 m. The platform speaker stays fixed.
    pub fn render(self, rate: u32) -> Vec<[f32; 2]> {
        let stems = self.synthesize(rate);
        let train = Source {
            attenuation: Attenuation { near: 4.0, far: 44.0, curve: Curve::Logarithmic },
            ..Source::default()
        };
        let speaker = Source { position: [-1.0, 1.8, -2.0], ..Source::default() };
        let mut voices = [
            Voice::new(train, &stems.wind, rate),
            Voice::new(train, &stems.brake, rate),
            Voice::new(speaker, &stems.chime, rate),
        ];
        let pillar = Occluder {
            bounds: Aabb { min: [-4.5, -1.5, -2.5], max: [-3.8, 3.0, -2.0] },
            cutoff_hz: 750.0,
            transmission: 0.55,
        };
        let station = Zone {
            bounds: Aabb { min: [-40.0, -1.5, -8.0], max: [40.0, 6.0, 8.0] },
            fade_m: 1.0,
            reverb: Reverb { wet: 0.20, rt60: 1.25 },
        };
        let mut mixer = Mixer::new(rate);
        let mut out = vec![[0.0; 2]; stems.wind.len()];
        const BLOCK: usize = 128;
        for (i, block) in out.chunks_mut(BLOCK).enumerate() {
            let remaining = (self.stop_s - (i * BLOCK) as f32 / rate as f32).max(0.0);
            let speed = self.approach_mps * remaining / self.stop_s;
            for voice in &mut voices[..2] {
                voice.source.position = [4.0 - 0.5 * speed * remaining, 0.0, -4.0];
                voice.source.velocity = [speed, 0.0, 0.0];
            }
            mixer.render(Listener::default(), &mut voices, &[pillar], &[station], block);
        }
        out
    }
}
