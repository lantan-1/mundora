#![forbid(unsafe_code)]

use audio::{train::Train, wav};
use std::{fs, io::{self, BufWriter, Write}, path::Path};

fn main() -> io::Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&dir)?;
    let path = dir.join("train_arrival.wav");
    let rate = 48_000;
    let frames = Train::default().render(rate);
    let mut file = BufWriter::new(fs::File::create(&path)?);
    wav::write(&mut file, rate, 2, frames.as_flattened())?;
    file.flush()?;
    drop(file);

    let wave = wav::read(&fs::read(&path)?)?;
    assert_eq!((wave.rate, wave.channels, wave.samples.len()), (rate, 2, frames.len() * 2));
    println!("{}  {} Hz  {} frames", path.display(), rate, frames.len());
    for ch in 0..2 {
        let samples = wave.samples.iter().skip(ch).step_by(2);
        let peak = samples.clone().map(|v| v.abs()).fold(0.0, f32::max);
        let rms = (samples.map(|&v| f64::from(v).powi(2)).sum::<f64>() / frames.len() as f64).sqrt();
        println!("{}  peak={peak:.6}  RMS={rms:.6}", ["L", "R"][ch]);
        assert!(rms > 0.001 && peak < 32767.0 / 32768.0, "silent or saturated channel");
    }
    Ok(())
}
