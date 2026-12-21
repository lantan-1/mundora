#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod character;
mod geometry;
mod ray;
mod rigid;
mod vector;

pub use character::{Character, Scene};
pub use geometry::{Aabb, Capsule, Contact, Plane};
pub use ray::{Hit, Ray};
pub use rigid::{step_boxes, Body};
pub use vector::Vec3;

pub const DT: f64 = 1.0 / 120.0;
pub const GRAVITY: f64 = 9.81;
const EPS: f64 = 1e-9;

/// Convert a station_demo position from spec Z-up to engine Y-up.
pub fn to_engine([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x.into(), z.into(), -f64::from(y))
}

/// Mirrors the greybox dimensions in engine/src/main.rs::build_scene.
pub fn actor_box(kind: &str, position: [f32; 3], scale: [f32; 3], solid: bool) -> Option<Aabb> {
    if !solid {
        return None;
    }
    let mut center = to_engine(position);
    let size = if kind == "vehicle" {
        center.y = 1.5;
        Vec3::new(92.0, 3.6, 3.0)
    } else {
        to_engine(scale).abs()
    };
    Some(Aabb::new(center, size * 0.5))
}
