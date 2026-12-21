use audio::*;
use std::f32::consts::FRAC_1_SQRT_2;

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

const BOX: Aabb = Aabb {
    min: [1.0, -1.0, -1.0],
    max: [3.0, 1.0, 1.0],
};

#[test]
fn curves_have_known_midpoints_and_monotone_falloff() {
    use Curve::*;
    for (curve, distance, expected) in [
        (Linear, 8.5, 0.5),
        (Logarithmic, 4.0, 0.5),
        (InverseSquare, 2.0, 0.25),
    ] {
        let a = Attenuation { near: 1.0, far: 16.0, curve };
        close(a.gain(distance), expected);
        close(a.gain(0.0), 1.0);
        close(a.gain(1.0), 1.0);
        close(a.gain(16.0), 0.0);
        let mut last = 1.0;
        for i in 0..2000 {
            let gain = a.gain(i as f32 * 0.01);
            assert!((0.0..=last).contains(&gain));
            last = gain;
        }
    }
}

#[test]
fn pan_conserves_power_and_respects_listener_rotation() {
    for i in -100..=100 {
        let [l, r] = equal_power(i as f32 / 100.0);
        close(l * l + r * r, 1.0);
    }
    let mut ear = Listener::default();
    let source = Source { position: [1.0, 0.0, 0.0], ..Source::default() };
    assert_eq!(source.spatialize(ear, &[], 48000).gains, [0.0, 1.0]);
    ear.right = [-2.0, 0.0, 0.0];
    assert_eq!(source.spatialize(ear, &[], 48000).gains, [1.0, 0.0]);
    ear.position = source.position;
    let p = source.spatialize(ear, &[], 48000);
    close(p.gains[0], FRAC_1_SQRT_2);
    close(p.gains[1], FRAC_1_SQRT_2);
    close(p.pitch, 1.0);
}

#[test]
fn doppler_uses_both_radial_velocities() {
    let pitch = |sx, lx| {
        let source = Source {
            position: [1.0, 0.0, 0.0],
            velocity: [sx, 100.0, 0.0],
            ..Source::default()
        };
        let ear = Listener { velocity: [lx, 0.0, 0.0], ..Listener::default() };
        source.spatialize(ear, &[], 48000).pitch
    };
    close(pitch(-20.0, 0.0), 343.0 / 323.0);
    close(pitch(20.0, 0.0), 343.0 / 363.0);
    close(pitch(20.0, 20.0), 1.0);
    close(pitch(0.0, 10.0), 353.0 / 343.0);
    close(pitch(-343.0, 0.0), 2.0);
}

#[test]
fn finite_segment_handles_parallel_axes_grazing_and_inside() {
    let a = [0.0; 3];
    let b = [4.0, 0.0, 0.0];
    assert!(BOX.intersects_segment(a, b));
    assert!(BOX.intersects_segment(b, a));
    assert!(BOX.intersects_segment(a, [2.0, 0.0, 0.0]));
    assert!(BOX.intersects_segment([0.0, 1.0, 0.0], [4.0, 1.0, 0.0]));
    assert!(!BOX.intersects_segment([0.0, 1.1, 0.0], [4.0, 1.1, 0.0]));
    assert!(!BOX.intersects_segment(a, [0.9, 0.0, 0.0]));
    assert!(!BOX.intersects_segment(a, [-4.0, 0.0, 0.0]));
    assert!(!BOX.intersects_segment(a, a));
}

#[test]
fn walls_multiply_transmission_and_keep_lowest_cutoff() {
    let wall = Occluder { bounds: BOX, cutoff_hz: 2000.0, transmission: 0.5 };
    let other = Occluder { cutoff_hz: 500.0, ..wall };
    let source = Source { position: [4.0, 0.0, 0.0], ..Source::default() };
    let clear = source.spatialize(Listener::default(), &[], 48000);
    let blocked = source.spatialize(Listener::default(), &[wall, other], 48000);
    close(clear.alpha, 1.0);
    close(blocked.gains[1], clear.gains[1] * 0.25);
    close(blocked.alpha, 0.063354);
}

#[test]
fn reverb_fades_from_box_boundary_and_normalizes_overlap() {
    let room = Zone {
        bounds: BOX,
        fade_m: 1.0,
        reverb: Reverb { wet: 0.4, rt60: 2.0 },
    };
    let hall = Zone { reverb: Reverb { wet: 0.8, rt60: 4.0 }, ..room };
    close(blend_zones([0.0; 3], &[room]).wet, 0.0);
    close(blend_zones([1.0, 0.0, 0.0], &[room]).wet, 0.0);
    close(blend_zones([1.5, 0.0, 0.0], &[room]).wet, 0.2);
    let mix = blend_zones([2.0, 0.0, 0.0], &[room, hall]);
    close(mix.wet, 0.6);
    close(mix.rt60, 3.0);
}
