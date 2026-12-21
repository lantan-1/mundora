use audio::*;

const RATE: u32 = 48000;

fn right(speed: f32) -> Source {
    Source {
        position: [1.0, 0.0, 0.0],
        velocity: [speed, 0.0, 0.0],
        ..Source::default()
    }
}

#[test]
fn sum_then_master_then_limit() {
    let mut mixer = Mixer::new(RATE);
    let mut voices = [
        Voice::new(right(0.0), &[0.5, -0.5], RATE),
        Voice::new(right(0.0), &[0.75, 0.5], RATE),
    ];
    mixer.master_gain = 0.5;
    let mut out = [[1.0; 2]; 3];
    mixer.render(Listener::default(), &mut voices, &[], &[], &mut out);
    assert_eq!(out, [[0.0, 0.625], [0.0; 2], [0.0; 2]]);
    assert!(voices.iter().all(Voice::finished));
}

#[test]
fn loud_voices_stay_below_full_scale_with_a_smooth_knee() {
    let mut voices: Vec<_> = (0..128)
        .map(|_| Voice::new(right(0.0), &[1.0, -1.0], RATE))
        .collect();
    let mut out = [[0.0; 2]; 2];
    Mixer::new(RATE).render(Listener::default(), &mut voices, &[], &[], &mut out);
    assert!(out[0][1] > 0.99 && out[0][1] < 1.0);
    assert_eq!(out[1][1], -out[0][1]);
    assert_eq!(soft_clip(0.8), 0.8);
    assert!(soft_clip(2.0) > soft_clip(1.0));
}

#[test]
fn doppler_advances_fractional_cursor_across_blocks() {
    let mut voice = [Voice::new(right(-343.0 / 3.0), &[0.0, 0.2, 0.4, 0.6], RATE)];
    let mut mixer = Mixer::new(RATE);
    let mut out = [[0.0; 2]; 4];
    for block in out.chunks_mut(1) {
        mixer.render(Listener::default(), &mut voice, &[], &[], block);
    }
    for (frame, expected) in out.iter().zip([0.0, 0.3, 0.6, 0.0]) {
        assert!((frame[1] - expected).abs() < 1e-6);
    }
}

#[test]
fn occlusion_filters_high_frequencies_and_preserves_state() {
    let wall = Occluder {
        bounds: Aabb { min: [0.4, -1.0, -1.0], max: [0.6, 1.0, 1.0] },
        cutoff_hz: 1000.0,
        transmission: 1.0,
    };
    let input: [f32; 256] = std::array::from_fn(|i| if i % 2 == 0 { 0.5 } else { -0.5 });
    let render = |block_size, walls: &[Occluder]| {
        let mut voice = [Voice::new(right(0.0), &input, RATE)];
        let mut mixer = Mixer::new(RATE);
        let mut out = [[0.0; 2]; 256];
        for block in out.chunks_mut(block_size) {
            mixer.render(Listener::default(), &mut voice, walls, &[], block);
        }
        out
    };
    let clear = render(256, &[]);
    let blocked = render(256, &[wall]);
    assert_eq!(blocked, render(13, &[wall]));
    assert_eq!(clear[255][1], -0.5);
    assert!(blocked.iter().all(|frame| frame[1].abs() < 0.07));
    assert!(blocked[0][1] > 0.05);
}

#[test]
fn reverb_keeps_decaying_after_voice_ends() {
    let room = Zone {
        bounds: Aabb { min: [-1.0; 3], max: [1.0; 3] },
        fade_m: 0.0,
        reverb: Reverb { wet: 0.5, rt60: 0.1 },
    };
    let mut mixer = Mixer::new(RATE);
    let mut impulse = [Voice::new(right(0.0), &[1.0], RATE)];
    let mut first = [[0.0; 2]];
    mixer.render(Listener::default(), &mut impulse, &[], &[room], &mut first);
    assert_eq!(first[0], [0.0, 0.5]);
    let mut tail = vec![[0.0; 2]; 12000];
    mixer.render(Listener::default(), &mut [], &[], &[room], &mut tail);
    for ch in 0..2 {
        assert!(tail[..2200].iter().any(|frame| frame[ch] > 0.1));
        assert!(tail[9600..].iter().all(|frame| frame[ch].abs() < 1e-4));
    }
}
