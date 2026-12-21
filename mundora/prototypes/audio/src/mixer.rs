use crate::{blend_zones, Listener, Occluder, Source, SpatialParams, Zone};

/// One mono clip, with persistent fractional playback and filter state.
pub struct Voice<'a> {
    pub source: Source,
    samples: &'a [f32],
    rate: u32,
    cursor: f64,
    low: f32,
    previous: Option<SpatialParams>,
}

impl<'a> Voice<'a> {
    pub fn new(source: Source, samples: &'a [f32], rate: u32) -> Self {
        assert!(rate > 0);
        Self {
            source,
            samples,
            rate,
            cursor: 0.0,
            low: 0.0,
            previous: None,
        }
    }

    pub fn finished(&self) -> bool {
        self.cursor >= self.samples.len() as f64
    }

    fn accumulate(&mut self, params: SpatialParams, rate: u32, out: &mut [[f32; 2]]) {
        let last = self.previous.replace(params).unwrap_or(params);
        let len = out.len() as f32;
        let ratio = self.rate as f64 / rate as f64;
        for (i, frame) in out.iter_mut().enumerate() {
            let index = self.cursor as usize;
            let Some(&a) = self.samples.get(index) else { break };
            let b = self.samples.get(index + 1).copied().unwrap_or(0.0);
            let x = a + (b - a) * self.cursor.fract() as f32;
            let t = (i + 1) as f32 / len;
            let ramp = |start, end| start + (end - start) * t;
            self.cursor += ratio * f64::from(ramp(last.pitch, params.pitch));
            self.low += ramp(last.alpha, params.alpha) * (x - self.low);
            for (ch, sample) in frame.iter_mut().enumerate() {
                *sample += self.low * ramp(last.gains[ch], params.gains[ch]);
            }
        }
    }
}

struct Comb {
    buffer: Vec<f32>,
    index: usize,
}

impl Comb {
    fn process(&mut self, input: f32, feedback: f32) -> f32 {
        let delayed = self.buffer[self.index];
        self.buffer[self.index] = input + feedback * delayed;
        self.index = (self.index + 1) % self.buffer.len();
        delayed
    }
}

/// Unity slope up to -1.94 dBFS, then approach full scale smoothly.
pub fn soft_clip(x: f32) -> f32 {
    let excess = x.abs() - 0.8;
    if excess <= 0.0 {
        x
    } else {
        x.signum() * (1.0 - 0.2 / (1.0 + 5.0 * excess))
    }
}

pub struct Mixer {
    rate: u32,
    pub master_gain: f32,
    combs: [Comb; 4],
}

impl Mixer {
    pub fn new(rate: u32) -> Self {
        assert!(rate > 0);
        Self {
            rate,
            master_gain: 1.0,
            combs: [0.0297, 0.0331, 0.0371, 0.0411].map(|seconds| Comb {
                buffer: vec![0.0; ((rate as f32 * seconds) as usize).max(1)],
                index: 0,
            }),
        }
    }

    /// Replace one block of stereo frames. The caller owns motion and clip lifetimes.
    pub fn render(
        &mut self,
        listener: Listener,
        voices: &mut [Voice<'_>],
        walls: &[Occluder],
        zones: &[Zone],
        out: &mut [[f32; 2]],
    ) {
        if out.is_empty() {
            return;
        }
        out.fill([0.0; 2]);
        for voice in voices {
            if voice.finished() {
                continue;
            }
            let params = voice.source.spatialize(listener, walls, self.rate);
            voice.accumulate(params, self.rate, out);
        }

        let room = blend_zones(listener.position, zones);
        let feedback = self.combs.each_ref().map(|comb| {
            let delay = comb.buffer.len() as f32 / self.rate as f32;
            0.001_f32.powf(delay / room.rt60.max(0.001)).min(0.999)
        });
        for frame in out {
            let send = if room.wet > 0.0 {
                (frame[0] + frame[1]) * 0.5
            } else {
                0.0
            };
            let mut tail = [0.0; 2];
            for (i, comb) in self.combs.iter_mut().enumerate() {
                tail[i % 2] += 0.5 * comb.process(send, feedback[i]);
            }
            for ch in 0..2 {
                let mix = frame[ch] * (1.0 - room.wet) + tail[ch] * room.wet;
                frame[ch] = soft_clip(mix * self.master_gain);
            }
        }
    }
}
