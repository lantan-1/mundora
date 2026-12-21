use crate::math::lerp;
use crate::{Pose, Quat, Result, Trs};
use std::array::from_fn;

fn blend(
    base: &[Trs],
    layer: &[Trs],
    weight: f32,
    mask: Option<&[f32]>,
    combine: impl Fn(usize, Trs, Trs, f32) -> Trs,
) -> Result<Pose> {
    if base.len() != layer.len() || !(0.0..=1.0).contains(&weight) {
        return Err("pose size mismatch or invalid blend weight");
    }
    if let Some(weights) = mask {
        if weights.len() != base.len() || weights.iter().any(|w| !(0.0..=1.0).contains(w)) {
            return Err("invalid joint mask");
        }
    }
    Ok(base.iter().zip(layer).enumerate().map(|(i, (&a, &b))| {
        let t = weight * mask.map_or(1.0, |weights| weights[i]);
        if t == 0.0 {
            a
        } else {
            combine(i, a, b, t)
        }
    }).collect())
}

/// Crossfade two sampled local poses. Sample each clip on its own clock.
pub fn crossfade(a: &[Trs], b: &[Trs], weight: f32, mask: Option<&[f32]>) -> Result<Pose> {
    blend(a, b, weight, mask, |_, a, b, t| Trs {
        translation: lerp(a.translation, b.translation, t),
        rotation: a.rotation.slerp(b.rotation, t),
        scale: lerp(a.scale, b.scale, t),
    })
}

/// Add local translation and scale differences, compose a weighted rotation delta.
pub fn additive(
    base: &[Trs],
    layer: &[Trs],
    reference: &[Trs],
    weight: f32,
    mask: Option<&[f32]>,
) -> Result<Pose> {
    if base.len() != reference.len() {
        return Err("reference pose size mismatch");
    }
    blend(base, layer, weight, mask, |i, a, b, t| {
        let r = reference[i];
        let delta = r.rotation.inverse() * b.rotation;
        Trs {
            translation: from_fn(|j| a.translation[j] + t * (b.translation[j] - r.translation[j])),
            rotation: a.rotation * Quat::IDENTITY.slerp(delta, t),
            scale: from_fn(|j| a.scale[j] + t * (b.scale[j] - r.scale[j])),
        }
    })
}
