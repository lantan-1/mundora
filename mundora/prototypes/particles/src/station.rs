//! Example settings in meters and seconds. Set the emitter origin in world space.

use crate::{Shape, Spawn, Update};

pub fn steam() -> (Spawn, Update) {
    let spawn = Spawn {
        rate: 30.,
        shape: Shape::Sphere { radius: 0.12 },
        lifetime: [2., 3.],
        velocity_min: [-0.15, 0.6, -0.15],
        velocity_max: [0.15, 1.2, 0.15],
        ..Spawn::default()
    };
    let update = Update {
        gravity: [0., 0.6, 0.],
        drag: 0.8,
        turbulence: 0.7,
        frequency: 0.6,
        sizes: [0.1, 0.55, 1.],
        colors: [
            [0.8, 0.85, 0.9, 0.],
            [0.8, 0.85, 0.9, 0.35],
            [0.8, 0.85, 0.9, 0.],
        ],
        ..Update::default()
    };
    (spawn, update)
}

/// Trigger with a nonzero burst when a contact event occurs.
pub fn sparks() -> (Spawn, Update) {
    let spawn = Spawn {
        shape: Shape::Cone { radius: 0.05, height: 0.1 },
        lifetime: [0.4, 1.],
        velocity_min: [-2., 1., -2.],
        velocity_max: [2., 4., 2.],
        ..Spawn::default()
    };
    let update = Update {
        drag: 0.3,
        restitution: 0.45,
        sizes: [0.04, 0.025, 0.],
        colors: [
            [6., 3., 1., 1.],
            [4., 1., 0.1, 0.8],
            [1., 0., 0., 0.],
        ],
        ..Update::default()
    };
    (spawn, update)
}

fn weather() -> Spawn {
    Spawn {
        origin: [0., 8., 0.],
        shape: Shape::Box { half_extents: [10., 0.25, 5.] },
        ..Spawn::default()
    }
}

pub fn rain() -> (Spawn, Update) {
    let spawn = Spawn {
        rate: 1200.,
        lifetime: [0.6, 0.7],
        velocity_min: [0., -11., 0.],
        velocity_max: [1., -9., 0.],
        ..weather()
    };
    let update = Update {
        sizes: [0.015, 0.015, 0.],
        colors: [[0.6, 0.75, 1., 0.4]; 3],
        restitution: 0.,
        ..Update::default()
    };
    (spawn, update)
}

pub fn snow() -> (Spawn, Update) {
    let spawn = Spawn {
        rate: 120.,
        lifetime: [7., 9.],
        velocity_min: [-0.2, -1.2, -0.2],
        velocity_max: [0.2, -0.8, 0.2],
        ..weather()
    };
    let update = Update {
        gravity: [0., -1., 0.],
        drag: 1.,
        turbulence: 0.8,
        frequency: 0.35,
        restitution: 0.,
        sizes: [0.025, 0.05, 0.],
        colors: [[1., 1., 1., 0.85]; 3],
        ..Update::default()
    };
    (spawn, update)
}
