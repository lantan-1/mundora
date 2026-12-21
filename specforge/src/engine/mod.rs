//! SpecForge real-time scene runtime. No platform source in the deterministic simulation.
#![allow(dead_code)]
pub mod math;
pub mod spec;
#[cfg(windows)]
pub mod window;
pub mod collision;
pub mod nav;
pub mod sim;
pub mod pilot;
pub mod archive;
pub mod geo;
pub mod shaders;
pub mod hud;
#[cfg(windows)]pub mod gl;
pub mod land;
pub mod architecture;
pub mod frame;
pub mod hero;
pub mod actors;
pub mod ue_math;
pub mod music;
pub mod book;
pub mod runtime;
#[cfg(windows)]pub mod audio_win;
pub mod progress;
#[cfg(not(target_arch="wasm32"))]pub mod capture;
#[cfg(all(target_os="linux",feature="vulkan"))]mod vulkan;
#[cfg(all(target_os="linux",feature="vulkan"))]pub mod driver_linux;
pub mod ue_anim;
pub mod ue_curve;
pub mod ue_spline;
pub mod ue_blend;
pub mod rig;
pub mod monuments;
#[cfg(test)]mod slot_tests;
