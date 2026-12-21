use animation::*;
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

fn near(actual: Vec3, expected: Vec3) {
    for (a, b) in actual.into_iter().zip(expected) {
        assert!((a - b).abs() < 1e-5, "{actual:?} vs {expected:?}");
    }
}

fn offset(x: f32) -> Trs {
    Trs { translation: [x, 0.0, 0.0], ..Trs::default() }
}

fn z_rotation(angle: f32) -> Quat {
    let (s, c) = (angle * 0.5).sin_cos();
    Quat::from_xyzw([0.0, 0.0, s, c]).unwrap()
}

fn rotated_x(rotation: Quat) -> Vec3 {
    Trs { rotation, ..Trs::default() }.matrix().transform_point([1.0, 0.0, 0.0])
}

#[test]
fn step_holds_until_exact_key_and_clamps_both_ends() {
    let t = Track::new(
        vec![(0.2, [1.0; 3]), (0.5, [2.0; 3]), (1.0, [3.0; 3])],
        Interpolation::Step,
    ).unwrap();
    for (time, value) in [(-1.0, 1.0), (0.499, 1.0), (0.5, 2.0), (1.0, 3.0), (2.5, 3.0)] {
        near(t.sample(time), [value; 3]);
    }
}

#[test]
fn independent_trs_channels_and_sparse_rest_fallback() -> Result<()> {
    let track = JointTrack {
        translation: Some(Track::new(
            vec![(0.25, [1.0; 3]), (0.75, [5.0; 3])], Interpolation::Linear,
        )?),
        rotation: Some(Track::new(
            vec![(0.0, Quat::IDENTITY), (2.0, Quat::from_xyzw([0.0, 0.0, 1.0, 0.0])?)],
            Interpolation::Linear,
        )?),
        scale: Some(Track::new(vec![(0.0, [1.0; 3]), (0.5, [4.0; 3])], Interpolation::Step)?),
    };
    let rest = [Trs::default(), Trs { scale: [2.0; 3], ..offset(7.0) }];
    let clip = Clip::new(2.0, Playback::Once, vec![track, JointTrack::default()])?;
    let pose = clip.sample(&rest, 0.5)?;
    near(pose[0].translation, [3.0; 3]);
    near(pose[0].scale, [4.0; 3]);
    near(rotated_x(pose[0].rotation), [FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0]);
    assert_eq!(pose[1], rest[1]);
    Ok(())
}

#[test]
fn slerp_short_arc_antipodes_and_near_identical_inputs() -> Result<()> {
    let q = z_rotation(FRAC_PI_2);
    let opposite = Quat::from_xyzw(q.xyzw().map(|x| -x))?;
    near(rotated_x(q.slerp(opposite, 0.5)), [0.0, 1.0, 0.0]);
    let short = Quat::IDENTITY.slerp(z_rotation(1.5 * PI), 0.5);
    near(rotated_x(short), [FRAC_1_SQRT_2, -FRAC_1_SQRT_2, 0.0]);
    let small = Quat::IDENTITY.slerp(z_rotation(0.001), 0.5);
    near(rotated_x(small), [1.0, 0.0005, 0.0]);
    Ok(())
}

#[test]
fn loop_wraps_backwards_once_holds_and_static_clip_is_valid() -> Result<()> {
    let joint = JointTrack {
        translation: Some(Track::new(vec![(0.0, [0.0; 3]), (1.0, [4.0; 3])], Interpolation::Linear)?),
        ..JointTrack::default()
    };
    let rest = [Trs { scale: [3.0; 3], ..offset(5.0) }];
    let cycle = Clip::new(1.0, Playback::Loop, vec![joint.clone()])?;
    let once = Clip::new(1.0, Playback::Once, vec![joint])?;
    for (time, looping, single) in [(-0.25, 3.0, 0.0), (1.0, 0.0, 4.0), (2.25, 1.0, 4.0)] {
        let pose = cycle.sample(&rest, time)?;
        near(pose[0].translation, [looping; 3]);
        near(pose[0].scale, rest[0].scale);
        near(once.sample(&rest, time)?[0].translation, [single; 3]);
    }
    let still = Clip::new(0.0, Playback::Loop, vec![JointTrack::default()])?;
    assert_eq!(still.sample(&rest, 99.0)?, rest);
    Ok(())
}

#[test]
fn crossfade_multiplies_mask_by_global_weight() -> Result<()> {
    let a = [Trs::default(); 3];
    let b = [Trs { scale: [3.0; 3], rotation: z_rotation(FRAC_PI_2), ..offset(8.0) }; 3];
    let pose = crossfade(&a, &b, 0.5, Some(&[0.0, 0.5, 1.0]))?;
    assert_eq!(pose[0], a[0]);
    near(pose[1].translation, [2.0, 0.0, 0.0]);
    near(pose[1].scale, [1.5; 3]);
    near(pose[2].translation, [4.0, 0.0, 0.0]);
    near(rotated_x(pose[2].rotation), [FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0]);
    Ok(())
}

#[test]
fn additive_rotation_uses_local_delta_from_nonidentity_reference() -> Result<()> {
    let x = Quat::from_xyzw([1.0, 0.0, 0.0, 1.0])?;
    let reference = Trs { rotation: x, scale: [2.0; 3], ..offset(3.0) };
    let layer = Trs { rotation: x * z_rotation(FRAC_PI_2), scale: [4.0; 3], ..offset(7.0) };
    let base = Trs { rotation: x.inverse(), ..offset(10.0) };
    let pose = additive(&[base; 2], &[layer; 2], &[reference; 2], 1.0, Some(&[0.5, 0.0]))?;
    near(pose[0].translation, [12.0, 0.0, 0.0]);
    near(pose[0].scale, [2.0; 3]);
    near(rotated_x(pose[0].rotation), [FRAC_1_SQRT_2, 0.0, -FRAC_1_SQRT_2]);
    assert_eq!(pose[1], base);
    Ok(())
}

#[test]
fn bind_pose_cancels_nonuniform_scale_and_rotated_hierarchy() -> Result<()> {
    let parent = Trs { scale: [2.0, -1.0, 0.5], rotation: z_rotation(FRAC_PI_2), ..offset(3.0) };
    let child = Trs { rotation: z_rotation(0.7), ..offset(1.0) };
    let rig = Skeleton::new(vec![None, Some(0), Some(1)], vec![parent, child, offset(-2.0)])?;
    let world = rig.world_matrices(rig.rest())?;
    near(world[1].transform_point([0.0; 3]), [3.0, 2.0, 0.0]);
    for matrix in rig.skin_matrices(rig.rest())? {
        for point in [[0.0; 3], [1.0, 2.0, 3.0], [-2.0, 0.1, 4.0]] {
            near(matrix.transform_point(point), point);
        }
    }
    Ok(())
}

#[test]
fn rigid_skinning_rotates_around_bind_joint_then_moves_with_parent() -> Result<()> {
    let rig = Skeleton::new(vec![None, Some(0)], vec![offset(1.0), offset(2.0)])?;
    let child = Trs { rotation: z_rotation(FRAC_PI_2), ..offset(2.0) };
    let palette = rig.skin_matrices(&[offset(4.0), child])?;
    let p = [4.0, 0.0, 0.0];
    near(skin_vertex(p, &[(1, 1.0)], &palette)?, [6.0, 1.0, 0.0]);
    near(skin_vertex(p, &[(0, 1.0), (1, 3.0)], &palette)?, [6.25, 0.75, 0.0]);
    Ok(())
}

#[test]
fn imported_bind_may_differ_from_rest() -> Result<()> {
    let rig = Skeleton::with_inverse_bind(vec![None], vec![offset(3.0)], vec![Mat4::IDENTITY])?;
    let palette = rig.skin_matrices(rig.rest())?;
    near(skin_vertex([1.0; 3], &[(0, 1.0)], &palette)?, [4.0, 1.0, 1.0]);
    Ok(())
}

#[test]
fn rejects_malformed_assets_and_incompatible_poses() -> Result<()> {
    let rest = [Trs::default()];
    assert!(Quat::from_xyzw([0.0; 4]).is_err());
    for t in [-1.0, 0.0, f32::NAN] {
        assert!(Track::new(vec![(0.0, [1.0; 3]), (t, [2.0; 3])], Interpolation::Linear).is_err());
    }
    let joint = JointTrack {
        scale: Some(Track::new(vec![(2.0, [1.0; 3])], Interpolation::Step)?),
        ..JointTrack::default()
    };
    assert!(Clip::new(1.0, Playback::Loop, vec![joint]).is_err());
    assert!(crossfade(&rest, &[], 0.5, None).is_err());
    assert!(crossfade(&rest, &rest, 0.5, Some(&[1.5])).is_err());
    assert!(additive(&rest, &rest, &[], 0.5, None).is_err());
    assert!(Skeleton::new(vec![Some(0)], rest.to_vec()).is_err());
    assert!(Skeleton::new(vec![None], vec![Trs { scale: [0.0; 3], ..rest[0] }]).is_err());
    let palette = [Mat4::IDENTITY];
    for influence in [(1, 1.0), (0, -1.0), (0, 0.0), (0, f32::NAN)] {
        assert!(skin_vertex([0.0; 3], &[influence], &palette).is_err());
    }
    Ok(())
}

#[test]
fn quaternion_normalization_handles_extreme_finite_magnitudes() -> Result<()> {
    for v in [f32::from_bits(1), f32::MIN_POSITIVE, f32::MAX] {
        let q = Quat::from_xyzw([0.0, 0.0, v, v])?;
        near(rotated_x(q), [0.0, 1.0, 0.0]);
        assert_eq!(Quat::IDENTITY.slerp(q, 1.0), q);
    }
    assert!(Quat::from_xyzw([f32::NAN; 4]).is_err());
    Ok(())
}
