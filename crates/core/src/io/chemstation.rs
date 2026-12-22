//! Agilent ChemStation `.ch` detector traces, format 130.
//!
//! Points are stored as 16-bit differences in short segments. A difference of
//! -32768 marks an absolute 32-bit value that follows it.
use super::ReadError;
use crate::model::Signal;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct ChFile {
    pub sample: String,
    pub operator: String,
    pub acquired: String,
    pub method: String,
    pub software: String,
    pub signal: Signal,
}

fn bytes<const N: usize>(b: &[u8], at: usize) -> Result<[u8; N], ReadError> {
    at.checked_add(N)
        .and_then(|end| b.get(at..end))
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| ReadError::Damaged(format!("file ends before byte {at}")))
}

/// A length byte followed by that many UTF-16LE characters.
fn text(b: &[u8], at: usize) -> Result<String, ReadError> {
    let len = bytes::<1>(b, at)?[0] as usize;
    let raw = b
        .get(at + 1..at + 1 + len * 2)
        .ok_or_else(|| ReadError::Damaged(format!("text at byte {at} runs past the end")))?;
    let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Ok(String::from_utf16_lossy(&units).trim().to_string())
}

pub fn read_ch(b: &[u8]) -> Result<ChFile, ReadError> {
    if b.get(..4) != Some(&b"\x03130"[..]) {
        return Err(ReadError::NotThisFormat("expected ChemStation format 130".into()));
    }
    let block = i32::from_be_bytes(bytes(b, 0x108)?);
    let start = usize::try_from(block - 1)
        .ok()
        .and_then(|n| n.checked_mul(512))
        .ok_or_else(|| ReadError::Damaged(format!("impossible data block {block}")))?;
    let t0 = i32::from_be_bytes(bytes(b, 0x11A)?) as f64 / 60_000.0;
    let t1 = i32::from_be_bytes(bytes(b, 0x11E)?) as f64 / 60_000.0;
    let scale = f64::from_be_bytes(bytes(b, 0x127C)?);
    if !scale.is_finite() || scale == 0.0 {
        return Err(ReadError::Damaged(format!("unusable scale factor {scale}")));
    }

    let mut values = Vec::new();
    let mut level: i64 = 0;
    let mut at = start;
    while at + 2 <= b.len() {
        let head = u16::from_be_bytes(bytes(b, at)?);
        if head >> 12 == 0 {
            break;
        }
        if head >> 12 != 1 {
            return Err(ReadError::Damaged(format!("unknown segment marker at byte {at}")));
        }
        at += 2;
        for _ in 0..head & 0x0FFF {
            let step = i16::from_be_bytes(bytes(b, at)?);
            at += 2;
            if step == i16::MIN {
                level = i32::from_be_bytes(bytes(b, at)?) as i64;
                at += 4;
            } else {
                level += step as i64;
            }
            values.push(level as f64 * scale);
        }
    }
    if values.len() < 2 || t1 <= t0 {
        return Err(ReadError::Damaged("no usable trace".into()));
    }
    let step_min = (t1 - t0) / (values.len() - 1) as f64;
    Ok(ChFile {
        sample: text(b, 0x35A)?,
        operator: text(b, 0x758)?,
        acquired: text(b, 0x957)?,
        method: text(b, 0xA0E)?,
        software: text(b, 0xC11)?,
        signal: Signal { name: text(b, 0x1075)?, units: text(b, 0x104C)?, start_min: t0, step_min, values },
    })
}
