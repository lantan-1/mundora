//! Per-pixel CPU reference for temporal reconstruction. See README for conventions.
#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod jitter;
mod reprojection;
mod resolve;

pub use jitter::{halton_2_3, jitter_pixels, jitter_uv, JITTER_PERIOD};
pub use reprojection::{reproject, Mat4, Reprojection};
pub use resolve::{clamp_history, BlendSettings, History, Resolved, Rgb};
