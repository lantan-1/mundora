use crate::math::lerp;
use crate::{Pose, Quat, Result, Trs, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interpolation {
    Step,
    Linear,
}

pub trait KeyValue: Copy {
    fn valid(self) -> bool;
    fn interpolate(self, other: Self, t: f32) -> Self;
}

impl KeyValue for Vec3 {
    fn valid(self) -> bool {
        self.iter().all(|v| v.is_finite())
    }

    fn interpolate(self, other: Self, t: f32) -> Self {
        lerp(self, other, t)
    }
}

impl KeyValue for Quat {
    fn valid(self) -> bool {
        true
    }

    fn interpolate(self, other: Self, t: f32) -> Self {
        self.slerp(other, t)
    }
}

#[derive(Debug, Clone)]
pub struct Track<T> {
    keys: Vec<(f32, T)>,
    interpolation: Interpolation,
}

impl<T: KeyValue> Track<T> {
    pub fn new(keys: Vec<(f32, T)>, interpolation: Interpolation) -> Result<Self> {
        if keys.is_empty() || keys.windows(2).any(|w| w[0].0 >= w[1].0) {
            return Err("expected nonempty, strictly increasing key times");
        }
        if keys.iter().any(|(t, v)| !t.is_finite() || *t < 0.0 || !v.valid()) {
            return Err("invalid key time or value");
        }
        Ok(Self { keys, interpolation })
    }

    fn end(&self) -> f32 {
        self.keys.last().unwrap().0
    }

    /// Hold the nearest endpoint outside the track's own time range.
    pub fn sample(&self, time: f32) -> T {
        let upper = self.keys.partition_point(|(t, _)| *t <= time);
        let (start, a) = self.keys[upper.saturating_sub(1)];
        if upper == 0 || upper == self.keys.len() || self.interpolation == Interpolation::Step {
            return a;
        }
        let (end, b) = self.keys[upper];
        a.interpolate(b, (time - start) / (end - start))
    }
}

#[derive(Debug, Clone, Default)]
pub struct JointTrack {
    pub translation: Option<Track<Vec3>>,
    pub rotation: Option<Track<Quat>>,
    pub scale: Option<Track<Vec3>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    Once,
    Loop,
}

#[derive(Debug, Clone)]
pub struct Clip {
    duration: f32,
    playback: Playback,
    tracks: Vec<JointTrack>,
}

impl Clip {
    pub fn new(duration: f32, playback: Playback, tracks: Vec<JointTrack>) -> Result<Self> {
        if !duration.is_finite() || duration < 0.0 || tracks.is_empty() {
            return Err("invalid clip duration or joint count");
        }
        for track in &tracks {
            if track.translation.as_ref().is_some_and(|t| t.end() > duration)
                || track.rotation.as_ref().is_some_and(|t| t.end() > duration)
                || track.scale.as_ref().is_some_and(|t| t.end() > duration)
            {
                return Err("key beyond clip duration");
            }
        }
        Ok(Self { duration, playback, tracks })
    }

    pub fn duration(&self) -> f32 {
        self.duration
    }

    pub fn joint_count(&self) -> usize {
        self.tracks.len()
    }

    /// Missing channels inherit the corresponding local rest component.
    pub fn sample(&self, rest: &[Trs], time: f32) -> Result<Pose> {
        if self.joint_count() != rest.len() || !time.is_finite() {
            return Err("mismatched rest pose or invalid time");
        }
        let t = match self.playback {
            Playback::Loop if self.duration > 0.0 => time.rem_euclid(self.duration),
            _ => time.clamp(0.0, self.duration),
        };
        Ok(self.tracks.iter().zip(rest).map(|(track, base)| Trs {
            translation: track.translation.as_ref().map_or(base.translation, |v| v.sample(t)),
            rotation: track.rotation.as_ref().map_or(base.rotation, |v| v.sample(t)),
            scale: track.scale.as_ref().map_or(base.scale, |v| v.sample(t)),
        }).collect())
    }
}
