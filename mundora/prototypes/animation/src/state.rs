use crate::{crossfade, Clip, Pose, Result, Trs};

/// Ordered speed samples sharing the same playback time in seconds.
#[derive(Debug)]
pub struct BlendSpace1D<'a> {
    samples: Vec<(f32, &'a Clip)>,
}

impl<'a> BlendSpace1D<'a> {
    pub fn new(samples: Vec<(f32, &'a Clip)>) -> Result<Self> {
        let count = samples.first().ok_or("empty blend space")?.1.joint_count();
        if samples.windows(2).any(|w| w[0].0 >= w[1].0)
            || samples.iter().any(|(s, c)| !s.is_finite() || c.joint_count() != count)
        {
            return Err("expected ordered speeds and matching joint counts");
        }
        Ok(Self { samples })
    }

    pub fn sample(&self, rest: &[Trs], time: f32, speed: f32) -> Result<Pose> {
        if !speed.is_finite() {
            return Err("invalid speed");
        }
        let upper = self.samples.partition_point(|(s, _)| *s <= speed);
        let (lo, a) = self.samples[upper.saturating_sub(1)];
        let left = a.sample(rest, time)?;
        if upper == 0 || upper == self.samples.len() || speed == lo {
            return Ok(left);
        }
        let (hi, b) = self.samples[upper];
        let weight = (speed - lo) / (hi - lo);
        crossfade(&left, &b.sample(rest, time)?, weight, None)
    }
}

#[derive(Debug)]
pub enum Motion<'a> {
    Clip(&'a Clip),
    BlendSpace(BlendSpace1D<'a>),
}

impl Motion<'_> {
    fn joint_count(&self) -> usize {
        match self {
            Self::Clip(c) => c.joint_count(),
            Self::BlendSpace(space) => space.samples[0].1.joint_count(),
        }
    }

    fn sample(&self, rest: &[Trs], time: f32, speed: f32) -> Result<Pose> {
        match self {
            Self::Clip(c) => c.sample(rest, time),
            Self::BlendSpace(space) => space.sample(rest, time, speed),
        }
    }
}

#[derive(Debug)]
pub struct State<'a> {
    pub name: &'a str,
    pub motion: Motion<'a>,
}

#[derive(Debug, Clone, Copy)]
pub enum Condition {
    SpeedAtLeast(f32),
    SpeedBelow(f32),
}

impl Condition {
    fn matches(self, speed: f32) -> bool {
        match self {
            Self::SpeedAtLeast(s) => speed >= s,
            Self::SpeedBelow(s) => speed < s,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Transition {
    pub from: usize,
    pub to: usize,
    pub when: Condition,
    pub duration: f32,
}

#[derive(Debug)]
struct Fade {
    to: usize,
    elapsed: f32,
    duration: f32,
}

#[derive(Debug)]
pub struct StateMachine<'a> {
    states: Vec<State<'a>>,
    transitions: Vec<Transition>,
    current: usize,
    time: f32,
    fade: Option<Fade>,
}

impl<'a> StateMachine<'a> {
    pub fn new(
        states: Vec<State<'a>>,
        transitions: Vec<Transition>,
        entry: usize,
    ) -> Result<Self> {
        if entry >= states.len() {
            return Err("invalid entry state");
        }
        let count = states[entry].motion.joint_count();
        if states.iter().any(|s| s.motion.joint_count() != count) {
            return Err("state joint counts differ");
        }
        for edge in &transitions {
            let (Condition::SpeedAtLeast(speed) | Condition::SpeedBelow(speed)) = edge.when;
            if edge.from >= states.len() || edge.to >= states.len() || !speed.is_finite()
                || !edge.duration.is_finite() || edge.duration < 0.0
            {
                return Err("invalid transition");
            }
        }
        Ok(Self { states, transitions, current: entry, time: 0.0, fade: None })
    }

    /// During a transition this remains the source state.
    pub fn current(&self) -> &State<'a> {
        &self.states[self.current]
    }

    /// Target state and its current pose weight, if fading.
    pub fn transition(&self) -> Option<(&State<'a>, f32)> {
        self.fade.as_ref().map(|f| (&self.states[f.to], f.elapsed / f.duration))
    }

    /// Take the first eligible edge at frame start. Fades cannot be interrupted.
    /// The target clock starts at zero and advances alongside the source clock.
    pub fn tick(&mut self, rest: &[Trs], speed: f32, dt: f32) -> Result<Pose> {
        if !speed.is_finite() || dt < 0.0 || !(self.time + dt).is_finite()
            || rest.len() != self.current().motion.joint_count()
        {
            return Err("invalid frame input");
        }
        if self.fade.is_none() {
            if let Some(edge) = self.transitions.iter()
                .find(|e| e.from == self.current && e.when.matches(speed))
            {
                self.fade = Some(Fade { to: edge.to, elapsed: 0.0, duration: edge.duration });
            }
        }

        self.time += dt;
        if let Some(fade) = &mut self.fade {
            fade.elapsed += dt;
            if fade.elapsed >= fade.duration {
                self.current = fade.to;
                self.time = fade.elapsed;
                self.fade = None;
            }
        }

        let pose = self.current().motion.sample(rest, self.time, speed)?;
        if let Some(fade) = &self.fade {
            let target = self.states[fade.to].motion.sample(rest, fade.elapsed, speed)?;
            crossfade(&pose, &target, fade.elapsed / fade.duration, None)
        } else {
            Ok(pose)
        }
    }
}
