//! In-memory RIFF/WAVE, little-endian PCM16, interleaved mono or stereo.
use std::io::{self, ErrorKind, Write};

#[derive(Debug)]
pub struct Wave {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "invalid or unsupported PCM16 WAV")
}

fn byte_rate(rate: u32, channels: u16) -> io::Result<u32> {
    if !(1..=2).contains(&channels) || rate == 0 {
        return Err(invalid());
    }
    rate.checked_mul(2 * channels as u32).ok_or_else(invalid)
}

pub fn write(mut out: impl Write, rate: u32, channels: u16, samples: &[f32]) -> io::Result<()> {
    let bytes_per_sec = byte_rate(rate, channels)?;
    if !samples.len().is_multiple_of(channels as usize) || !samples.iter().all(|s| s.is_finite()) {
        return Err(invalid());
    }
    let n = u32::try_from(samples.len()).map_err(|_| invalid())?;
    let size = n.checked_mul(2).and_then(|v| v.checked_add(36)).ok_or_else(invalid)?;
    out.write_all(b"RIFF")?;
    out.write_all(&size.to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&channels.to_le_bytes())?;
    out.write_all(&rate.to_le_bytes())?;
    out.write_all(&bytes_per_sec.to_le_bytes())?;
    out.write_all(&(channels * 2).to_le_bytes())?;
    out.write_all(&16u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&(n * 2).to_le_bytes())?;
    for &x in samples {
        let pcm = (x.clamp(-1.0, 1.0) * 32768.0).round() as i16;
        out.write_all(&pcm.to_le_bytes())?;
    }
    Ok(())
}

fn u16_at(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(data[offset..offset + 2].try_into().unwrap())
}

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

pub fn read(bytes: &[u8]) -> io::Result<Wave> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(invalid());
    }
    let riff = bytes[8..].get(..u32_at(bytes, 4) as usize).ok_or_else(invalid)?;
    let mut rest = riff.get(4..).ok_or_else(invalid)?;
    let (mut format, mut data) = (None, None);
    while !rest.is_empty() {
        let header = rest.get(..8).ok_or_else(invalid)?;
        let len = u32_at(header, 4) as usize;
        let chunk = rest[8..].get(..len).ok_or_else(invalid)?;
        match &header[..4] {
            b"fmt " if format.is_none() && len >= 16 => format = Some(chunk),
            b"data" if data.is_none() => data = Some(chunk),
            b"fmt " | b"data" => return Err(invalid()),
            _ => {}
        }
        rest = rest[8 + len..].get(len % 2..).ok_or_else(invalid)?;
    }
    let fmt = format.ok_or_else(invalid)?;
    let data = data.ok_or_else(invalid)?;
    let channels = u16_at(fmt, 2);
    let rate = u32_at(fmt, 4);
    if u16_at(fmt, 0) != 1
        || u16_at(fmt, 14) != 16
        || byte_rate(rate, channels)? != u32_at(fmt, 8)
        || u16_at(fmt, 12) != channels * 2
        || !data.len().is_multiple_of(channels as usize * 2)
    {
        return Err(invalid());
    }
    let samples = data
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0)
        .collect();
    Ok(Wave { rate, channels, samples })
}
