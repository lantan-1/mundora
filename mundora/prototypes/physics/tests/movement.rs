use physics::{actor_box, to_engine, Aabb, Character, Plane, Scene, Vec3, DT};

fn walk(c: &mut Character, s: &Scene<'_>, velocity: Vec3, ticks: usize) {
    for _ in 0..ticks {
        c.tick(s, velocity, false);
    }
}

fn floor() -> Aabb {
    actor_box("static_mesh", [0.0, 0.0, -0.1], [60.0, 12.0, 0.2], true).unwrap()
}

#[test]
fn drop_onto_station_floor_and_jump_once() {
    let scene = Scene { boxes: &[floor()], planes: &[] };
    let spawn = to_engine([-18.0, 0.0, 0.0]);
    let mut c = Character::new(spawn + Vec3::Y * 8.0);
    walk(&mut c, &scene, Vec3::ZERO, 60);
    assert!(!c.grounded && c.velocity.y < -4.8);
    walk(&mut c, &scene, Vec3::ZERO, 240);
    assert!(c.grounded && (c.capsule.feet() - spawn).length() < 1e-8);
    c.tick(&scene, Vec3::ZERO, true);
    assert!(!c.grounded && c.velocity.y > 4.9);
    walk(&mut c, &scene, Vec3::ZERO, 59);
    assert!((1.2..1.3).contains(&c.capsule.feet().y));
    let vy = c.velocity.y;
    c.tick(&scene, Vec3::ZERO, true);
    assert!(c.velocity.y < vy);
    walk(&mut c, &scene, Vec3::ZERO, 120);
    assert!(c.grounded && c.velocity == Vec3::ZERO);
}

#[test]
fn slide_along_thin_wall_without_losing_tangent_speed() {
    let wall = Aabb::new(Vec3::new(2.01, 1.5, 0.0), Vec3::new(0.01, 1.5, 8.0));
    let scene = Scene { boxes: &[wall], planes: &[Plane::ground(0.0)] };
    let mut c = Character::new(Vec3::ZERO);
    walk(&mut c, &scene, Vec3::new(4.0, 0.0, -3.0), 120);
    let expected = Vec3::new(1.68, 0.0, -3.0);
    assert!((c.capsule.feet() - expected).length() < 1e-7, "{c:?}");
    assert!(c.grounded && c.velocity.x.abs() < 1e-7);
    c = Character::new(Vec3::ZERO);
    c.tick(&scene, Vec3::X * (5.0 / DT), false);
    assert!((c.capsule.feet().x - 1.68).abs() < 1e-7);
}

fn step(height: f64) -> Aabb {
    Aabb::new(Vec3::new(2.0, height * 0.5, 0.0), Vec3::new(1.0, height * 0.5, 1.0))
}

#[test]
fn walk_up_40cm_and_fall_off_other_side() {
    let scene = Scene { boxes: &[step(0.4)], planes: &[Plane::ground(0.0)] };
    let mut c = Character::new(Vec3::ZERO);
    for _ in 0..120 {
        c.tick(&scene, Vec3::X * 2.0, false);
        assert!(c.grounded);
    }
    assert!((c.capsule.feet() - Vec3::new(2.0, 0.4, 0.0)).length() < 1e-7);
    walk(&mut c, &scene, Vec3::X * 2.0, 90);
    assert!(!c.grounded && c.velocity.y < 0.0);
    walk(&mut c, &scene, Vec3::ZERO, 60);
    assert!(c.grounded && c.capsule.feet().y.abs() < 1e-7);
}

#[test]
fn reject_tall_step_and_low_ceiling() {
    let roof = Aabb::new(Vec3::new(0.0, 2.1, 0.0), Vec3::new(5.0, 0.1, 5.0));
    for boxes in [vec![step(0.401)], vec![step(0.4), roof]] {
        let scene = Scene { boxes: &boxes, planes: &[Plane::ground(0.0)] };
        let mut c = Character::new(Vec3::ZERO);
        walk(&mut c, &scene, Vec3::X * 2.0, 120);
        assert!((c.capsule.feet().x - 0.68).abs() < 1e-7 && c.grounded, "{c:?}");
    }
}

fn slope(angle: f64) -> (Plane, Character) {
    let (sin, cos) = angle.to_radians().sin_cos();
    let n = Vec3::new(-sin, cos, 0.0);
    let feet = n * 0.32 - Vec3::Y * 0.32;
    (Plane::new(Vec3::ZERO, n), Character::new(feet))
}

#[test]
fn climb_walkable_slope_then_hold_and_descend() {
    for angle in [30.0, 45.0] {
        let (plane, mut c) = slope(angle);
        let scene = Scene { boxes: &[], planes: &[plane] };
        let start = c.capsule.feet();
        walk(&mut c, &scene, Vec3::X, 120);
        let top = c.capsule.feet();
        assert!(c.grounded && (top.y - start.y - angle.to_radians().tan()).abs() < 1e-7);
        walk(&mut c, &scene, Vec3::ZERO, 120);
        assert!((top - c.capsule.feet()).length() < 1e-7);
        walk(&mut c, &scene, -Vec3::X, 120);
        assert!((start - c.capsule.feet()).length() < 1e-7);
    }
}

#[test]
fn steep_slope_accelerates_down_even_with_uphill_input() {
    let (plane, mut c) = slope(60.0);
    let scene = Scene { boxes: &[], planes: &[plane] };
    let start = c.capsule.feet();
    walk(&mut c, &scene, Vec3::X * 4.0, 120);
    let travel = c.capsule.feet() - start;
    assert!(!c.grounded && travel.x < -2.0 && travel.y < -3.5, "{c:?}");
    assert!(c.velocity.y < -7.0);
    assert!(c.capsule.contact_plane(plane).unwrap().depth < 1e-8);
}

#[test]
fn jump_hits_ceiling_and_returns() {
    let scene = Scene {
        boxes: &[],
        planes: &[Plane::ground(0.0), Plane::new(Vec3::Y * 2.0, -Vec3::Y)],
    };
    let mut c = Character::new(Vec3::ZERO);
    c.tick(&scene, Vec3::ZERO, true);
    for _ in 0..120 {
        c.tick(&scene, Vec3::ZERO, false);
        assert!(c.capsule.feet().y <= 0.200001);
    }
    assert!(c.grounded);
}

#[test]
fn station_scale_rounding_preserves_exact_step_limit() {
    let block = actor_box("static_mesh", [2.0, 0.0, 0.2], [2.0, 2.0, 0.4], true).unwrap();
    let scene = Scene { boxes: &[floor(), block], planes: &[] };
    let mut c = Character::new(Vec3::ZERO);
    walk(&mut c, &scene, Vec3::X * 2.0, 120);
    assert!((c.capsule.feet().y - 0.4).abs() < 1e-7, "{c:?}");
}
