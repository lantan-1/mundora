use physics::{step_boxes, Aabb, Body, Vec3, GRAVITY, DT};

fn floor() -> Body {
    Body::fixed(Aabb::new(-Vec3::Y * 0.5, Vec3::new(50.0, 0.5, 50.0)))
}

fn cube(center: Vec3, mass: f64) -> Body {
    Body::dynamic(Aabb::new(center, Vec3::new(0.5, 0.5, 0.5)), mass)
}

fn simulate(bodies: &mut [Body], ticks: usize) {
    for _ in 0..ticks {
        step_boxes(bodies);
    }
}

#[test]
fn six_box_stack_settles_and_stays_asleep() {
    for reverse in [true, false] {
        let mut bodies = vec![floor()];
        for i in 0..6 {
            bodies.push(cube(Vec3::Y * (1.0 + i as f64 * 1.2), 1.0));
        }
        if reverse {
            bodies.reverse();
        }
        simulate(&mut bodies, 600);
        if reverse {
            bodies.reverse();
        }
        let settled = bodies.clone();
        simulate(&mut bodies, 1200);
        assert_eq!(bodies[0].bounds, floor().bounds);
        for (i, b) in bodies.iter().enumerate().skip(1) {
            assert!(b.sleeping() && b.velocity() == Vec3::ZERO, "{i} {b:?}");
            assert!((b.bounds.center.y - (i as f64 - 0.5)).abs() < 0.001, "{i} {b:?}");
            assert_eq!(settled[i].bounds, b.bounds);
        }
    }
}

#[test]
fn impulse_wakes_body_and_friction_stops_it() {
    let mut bodies = [floor(), cube(Vec3::Y * 0.5, 2.0)];
    simulate(&mut bodies, 80);
    assert!(bodies[1].sleeping());
    bodies[1].apply_impulse(Vec3::X * 6.0);
    assert!(!bodies[1].sleeping());
    step_boxes(&mut bodies);
    let expected = 3.0 - 0.6 * GRAVITY * DT;
    assert!((bodies[1].velocity().x - expected).abs() < 1e-8);
    simulate(&mut bodies, 240);
    assert!(bodies[1].sleeping());
    assert!((0.7..0.85).contains(&bodies[1].bounds.center.x));
}

#[test]
fn sleeping_body_falls_when_floor_removed() {
    let mut bodies = [floor(), cube(Vec3::Y * 0.5, 2.0)];
    simulate(&mut bodies, 90);
    assert!(bodies[1].sleeping());
    simulate(&mut bodies[1..], 60);
    assert!(!bodies[1].sleeping() && bodies[1].bounds.center.y < 0.0);
}

#[test]
fn impact_wakes_sleeping_box() {
    let mut bodies = [floor(), cube(Vec3::Y * 0.5, 1.0), cube(Vec3::new(-2.0, 0.5, 0.0), 1.0)];
    simulate(&mut bodies, 90);
    assert!(bodies[1].sleeping());
    bodies[2].apply_impulse(Vec3::X * 8.0);
    simulate(&mut bodies, 30);
    assert!(bodies[1].velocity().x > 1.0);
}

#[test]
fn unequal_mass_elastic_impact_conserves_horizontal_momentum() {
    let mut bodies = [cube(-Vec3::X, 1.0), cube(Vec3::ZERO, 3.0)];
    bodies[0].restitution = 1.0;
    bodies[0].apply_impulse(Vec3::X * 4.0);
    step_boxes(&mut bodies);
    assert!((bodies[0].velocity().x + 2.0).abs() < 1e-8);
    assert!((bodies[1].velocity().x - 2.0).abs() < 1e-8);
    let separation = bodies[1].bounds.center.x - bodies[0].bounds.center.x;
    assert!((separation - 1.0).abs() < 1e-8);
}
