#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod blend;
mod clip;
mod math;
mod skeleton;
mod state;

pub use blend::{additive, crossfade};
pub use clip::{Clip, Interpolation, JointTrack, KeyValue, Playback, Track};
pub use math::{Mat4, Quat, Trs, Vec3};
pub use skeleton::{skin_vertex, Skeleton};
pub use state::{BlendSpace1D, Condition, Motion, State, StateMachine, Transition};

/// Local transforms in skeleton order.
pub type Pose = Vec<Trs>;
pub type Result<T> = std::result::Result<T, &'static str>;
