use crate::{Result, json::Json};
use std::{borrow::Cow, fs, path::Path};

fn word(bytes: &[u8]) -> usize {
    u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize
}

/// GLB has a 12-byte header followed by aligned chunks. Unknown trailing chunks are optional.
pub fn split(bytes: &[u8]) -> Result<(&[u8], Option<&[u8]>)> {
    if !bytes.starts_with(b"glTF") {
        return Ok((bytes, None));
    }
    if bytes.len() < 12 || word(&bytes[4..]) != 2 || word(&bytes[8..]) != bytes.len() {
        return Err("invalid GLB header, version or length".into());
    }
    let mut rest = &bytes[12..];
    let mut json = None;
    let mut bin = None;
    let mut index = 0;
    while !rest.is_empty() {
        let header = rest.get(..8).ok_or("short GLB chunk header")?;
        let len = word(header);
        if !len.is_multiple_of(4) || len > rest.len() - 8 {
            return Err("invalid GLB chunk length".into());
        }
        let payload = &rest[8..8 + len];
        match (&header[4..], index) {
            (b"JSON", 0) => json = Some(payload),
            (b"BIN\0", 1) => bin = Some(payload),
            (b"JSON" | b"BIN\0", _) | (_, 0) => return Err("invalid GLB chunk order".into()),
            _ => {}
        }
        rest = &rest[8 + len..];
        index += 1;
    }
    Ok((json.ok_or("missing GLB JSON")?, bin))
}

fn base64(text: &str) -> Result<Vec<u8>> {
    let digits = text.trim_end_matches('=');
    let padding = text.len() - digits.len();
    if padding > 2 || !text.len().is_multiple_of(4) {
        return Err("invalid base64 padding".into());
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut bits = 0u16;
    let mut count = 0;
    for b in digits.bytes() {
        let value = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("invalid base64 character".into()),
        };
        bits = (bits << 6) | value as u16;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    if bits & ((1 << count) - 1) != 0 {
        return Err("nonzero base64 padding bits".into());
    }
    Ok(out)
}

fn external(base: &Path, uri: &str) -> Result<Vec<u8>> {
    let mut bytes = uri.bytes();
    let mut decoded = Vec::new();
    while let Some(byte) = bytes.next() {
        decoded.push(if byte == b'%' {
            let mut hex = || bytes.next().and_then(|b| (b as char).to_digit(16)).ok_or("bad URI escape");
            (hex()? * 16 + hex()?) as u8
        } else {
            byte
        });
    }
    let name = String::from_utf8(decoded).map_err(|e| e.to_string())?;
    if name.contains([':', '\\']) || name.starts_with('/') || uri.contains(['?', '#']) {
        return Err("expected a relative file URI".into());
    }
    let dir = base.canonicalize().map_err(|e| e.to_string())?;
    let file = dir.join(name).canonicalize().map_err(|e| format!("{uri}: {e}"))?;
    if !file.starts_with(dir) || !file.is_file() {
        return Err("buffer must be a file under the asset directory".into());
    }
    fs::read(file).map_err(|e| format!("{uri}: {e}"))
}

pub fn read<'a>(root: &Json, bin: Option<&'a [u8]>, base: Option<&Path>) -> Result<Vec<Cow<'a, [u8]>>> {
    let mut buffers = Vec::new();
    for (i, spec) in root.list("buffers")?.iter().enumerate() {
        let len = spec.field("byteLength")?.index()?;
        let data = match spec.get("uri")? {
            Some(uri) => {
                let uri = uri.string()?;
                let mut bytes = if let Some(data) = uri.strip_prefix("data:") {
                    let (meta, text) = data.split_once(',').ok_or("bad data URI")?;
                    if !meta.ends_with(";base64") {
                        return Err("expected base64 data URI".into());
                    }
                    base64(text)?
                } else {
                    external(base.ok_or("use load(path) for external buffers")?, uri)?
                };
                if bytes.len() < len {
                    return Err(format!("buffers[{i}] shorter than byteLength"));
                }
                bytes.truncate(len);
                Cow::Owned(bytes)
            }
            None => {
                let bytes = bin.filter(|_| i == 0).ok_or("missing buffer URI or GLB BIN")?;
                if bytes.len() < len || bytes.len() - len > 3 {
                    return Err("GLB BIN length mismatch".into());
                }
                Cow::Borrowed(&bytes[..len])
            }
        };
        buffers.push(data);
    }
    Ok(buffers)
}
