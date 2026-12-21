use audio::{train::Train, wav};

#[test]
fn pcm16_endpoints_interleaving_and_unknown_odd_chunk() {
    let mut bytes = Vec::new();
    wav::write(&mut bytes, 44100, 2, &[-1.0, 1.0, 0.5, -0.25]).unwrap();
    assert_eq!(&bytes[44..], &[0, 128, 255, 127, 0, 64, 0, 224]);
    bytes.splice(12..12, *b"JUNK\x01\0\0\0X\0");
    bytes[4..8].copy_from_slice(&54u32.to_le_bytes());
    let wave = wav::read(&bytes).unwrap();
    assert_eq!((wave.channels, wave.rate), (2, 44100));
    assert_eq!(wave.samples, [-1.0, 32767.0 / 32768.0, 0.5, -0.25]);
}

#[test]
fn invalid_wav_returns_errors() {
    let mut bytes = Vec::new();
    assert!(wav::write(&mut bytes, 44100, 2, &[0.0]).is_err());
    assert!(wav::write(&mut bytes, 44100, 1, &[f32::NAN]).is_err());
    wav::write(&mut bytes, 44100, 1, &[0.5]).unwrap();
    assert_eq!(wav::read(&bytes).unwrap().samples, [0.5]);
    for end in 0..bytes.len() {
        assert!(wav::read(&bytes[..end]).is_err());
    }
    for offset in [0, 8, 16, 20, 22, 28, 32, 34, 40] {
        let mut bad = bytes.clone();
        bad[offset] = 255;
        assert!(wav::read(&bad).is_err());
    }
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

#[test]
fn seeded_noise_braking_and_station_chime_follow_their_envelopes() {
    let train = Train::default();
    let stems = train.synthesize(16000);
    assert_eq!(stems.wind, train.synthesize(16000).wind);
    assert_ne!(stems.wind, Train { seed: 7, ..train }.synthesize(16000).wind);
    assert!(rms(&stems.wind[..32000]) > 0.05);
    assert_eq!(rms(&stems.brake[..32000]), 0.0);
    assert!(rms(&stems.brake[64000..80000]) > 0.05);
    assert_eq!(rms(&stems.chime[..88000]), 0.0);
    assert!(rms(&stems.chime[92000..104000]) > 0.05);
    assert_eq!(rms(&stems.wind[88000..]), 0.0);
    assert_eq!(rms(&stems.brake[88000..]), 0.0);
}

#[test]
fn arrival_survives_pcm_roundtrip_and_moves_across_platform() {
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_audio"))
        .status()
        .unwrap();
    assert!(status.success());
    let bytes = std::fs::read("target/train_arrival.wav").unwrap();
    let wave = wav::read(&bytes).unwrap();
    assert_eq!((wave.rate, wave.channels), (48000, 2));
    assert_eq!(wave.samples.len(), 8 * 48000 * 2);
    assert!(wave.samples.iter().all(|s| s.abs() < 0.999));
    let levels = |sec: usize| {
        let window = &wave.samples[sec * 96000..(sec + 1) * 96000];
        [0, 1].map(|ch| {
            let power = window.chunks_exact(2).map(|p| p[ch].powi(2)).sum::<f32>();
            (power / 48000.0).sqrt()
        })
    };
    let [l, r] = levels(1);
    assert!(l > 0.005 && l > r);
    let [l, r] = levels(4);
    assert!(r > 0.05 && r > l);
    let [l, r] = levels(6);
    assert!(l > 0.01 && r > 0.01);
}
