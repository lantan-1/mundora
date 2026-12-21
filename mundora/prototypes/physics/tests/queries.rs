use physics::{actor_box, to_engine, Aabb, Capsule, Plane, Ray, Vec3};

fn cube() -> Aabb {
    Aabb::new(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0))
}

fn capsule() -> Capsule {
    Capsule::new(-Vec3::Y * 1.5, 0.5, 3.0)
}

#[test]
fn spec_mapping_respects_solid_and_vehicle_override() {
    let p = [-4.0, 5.6, 1.1];
    let scale = [2.0, 0.15, 2.2];
    assert!(actor_box("static_mesh", p, scale, false).is_none());
    let door = actor_box("interactable", p, scale, true).unwrap();
    assert_eq!(door.center, to_engine(p));
    assert!((door.half - Vec3::new(1.0, 1.1, 0.075)).length() < 1e-6);
    let train = actor_box("vehicle", [-80.0, 9.0, 0.0], [1.0; 3], true).unwrap();
    assert_eq!(train.center, Vec3::new(-80.0, 1.5, -9.0));
    assert_eq!(train.half, Vec3::new(46.0, 1.8, 1.5));
}

#[test]
fn rounded_corner_rejects_false_positive_and_returns_diagonal_normal() {
    let mut c = capsule();
    c.center = Vec3::new(1.4, 0.0, 1.4);
    assert!(c.contact_box(cube()).is_none());
    c.center = Vec3::new(1.3, 0.0, 1.3);
    let hit = c.contact_box(cube()).unwrap();
    assert!((hit.normal - (Vec3::X + Vec3::Z).normalized()).length() < 1e-8);
    c.center += hit.normal * hit.depth;
    assert!(c.contact_box(cube()).unwrap().depth < 1e-8);
}

#[test]
fn embedded_axis_and_ground_depth() {
    let mut c = capsule();
    let hit = c.contact_box(cube()).unwrap();
    assert_eq!(hit.depth, 1.5);
    c.center += hit.normal * hit.depth;
    assert_eq!(c.contact_box(cube()).unwrap().depth, 0.0);
    let floor = c.contact_plane(Plane::ground(-1.25)).unwrap();
    assert_eq!(floor.normal, Vec3::Y);
    assert_eq!(floor.depth, 0.25);
}

#[test]
fn box_slabs_handle_parallel_rays_and_range_limit() {
    let origin = Vec3::X * 3.0;
    let hit = Ray::new(origin, -Vec3::X * 3.0, 2.0).cast_box(cube()).unwrap();
    assert_eq!(hit.distance, 2.0);
    assert_eq!(hit.point, Vec3::X);
    assert_eq!(hit.normal, Vec3::X);
    assert!(Ray::new(origin, -Vec3::X, 1.99).cast_box(cube()).is_none());
    assert!(Ray::new(origin, Vec3::Y, 8.0).cast_box(cube()).is_none());
    assert!(Ray::new(origin, Vec3::X, 8.0).cast_box(cube()).is_none());
}

#[test]
fn capsule_side_caps_tangent_and_miss() {
    for axis in [Vec3::X, -Vec3::Y, Vec3::Y] {
        let hit = Ray::new(axis * 3.0, -axis, 5.0).cast_capsule(capsule()).unwrap();
        assert_eq!(hit.distance, if axis == Vec3::X { 2.5 } else { 1.5 });
        assert_eq!(hit.normal, axis);
    }
    let tangent = Ray::new(Vec3::new(0.5, 0.0, -3.0), Vec3::Z, 3.0);
    assert_eq!(tangent.cast_capsule(capsule()).unwrap().distance, 3.0);
    let miss = Ray::new(Vec3::new(0.45, 1.45, -3.0), Vec3::Z, 10.0);
    assert!(miss.cast_capsule(capsule()).is_none());
    assert!(Ray::new(Vec3::Y * 3.0, -Vec3::Y, 1.4).cast_capsule(capsule()).is_none());
}

#[test]
fn rays_starting_inside_report_zero() {
    let ray = Ray::new(Vec3::ZERO, Vec3::Z, 0.0);
    for hit in [ray.cast_box(cube()), ray.cast_capsule(capsule())] {
        let hit = hit.unwrap();
        assert_eq!(hit.distance, 0.0);
        assert_eq!(hit.normal, -Vec3::Z);
    }
}
