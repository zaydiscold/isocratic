//! Agilent `.ch` detector traces from ChemStation, OpenLab and MassHunter GC: one detector signal
//! per file. The number at the start of the file says how it is laid out.
//!
//! | Number | Made by | Points |
//! |---|---|---|
//! | 30, 130 | LC | 16-bit differences in short segments |
//! | 81, 181 | GC | differences of differences |
//! | 179 | GC and OpenLab | plain 64-bit numbers |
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

pub(super) fn bytes<const N: usize>(b: &[u8], at: usize) -> Result<[u8; N], ReadError> {
    at.checked_add(N)
        .and_then(|end| b.get(at..end))
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| ReadError::Damaged(format!("file ends before byte {at}")))
}

/// The layout number, when this is an Agilent trace we can read.
pub fn version(b: &[u8]) -> Option<u32> {
    let len = *b.first()? as usize;
    let v = std::str::from_utf8(b.get(1..1 + len)?).ok()?.parse().ok()?;
    [30, 81, 130, 179, 181].contains(&v).then_some(v)
}

/// Where the header keeps each thing. Newer files store text as UTF-16.
struct Header {
    wide: bool,
    sample: usize,
    operator: usize,
    acquired: usize,
    method: usize,
    software: usize,
    units: usize,
    name: usize,
    shift: usize,
    scale: usize,
}
const OLD: Header = Header { wide: false, sample: 0x18, operator: 0x94, acquired: 0xB2, method: 0xE4, software: 0x142, units: 0x244, name: 0x254, shift: 0x27C, scale: 0x284 };
const NEW: Header = Header { wide: true, sample: 0x35A, operator: 0x758, acquired: 0x957, method: 0xA0E, software: 0xC11, units: 0x104C, name: 0x1075, shift: 0x1274, scale: 0x127C };

/// A length byte followed by that many characters.
pub(super) fn text(b: &[u8], at: usize, wide: bool) -> Result<String, ReadError> {
    let len = bytes::<1>(b, at)?[0] as usize;
    let raw = b
        .get(at + 1..at + 1 + len * (1 + wide as usize))
        .ok_or_else(|| ReadError::Damaged(format!("text at byte {at} runs past the end")))?;
    let s = if wide {
        String::from_utf16_lossy(&raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<u16>>())
    } else {
        raw.iter().map(|c| *c as char).collect()
    };
    Ok(s.trim_matches(|c: char| c.is_whitespace() || c == '\0').to_string())
}

/// Finds what else lies in a run's .D folder and is not read. `names` are the other files in it.
/// Gives the files that count, and the note about them. A reader for one of these takes its line away.
pub fn unread(names: &[String]) -> (Vec<String>, Option<String>) {
    let spectra = |n: &str| n.ends_with(".uv") || n == "dad1.sp";
    let masses = |n: &str| n.ends_with(".ms") || n == "msscan.bin" || n == "msprofile.bin";
    let (mut files, mut what) = (vec![], vec![]);
    for (test, kind) in [(&spectra as &dyn Fn(&str) -> bool, "diode-array spectra"), (&masses, "mass spectra")] {
        let before = files.len();
        files.extend(names.iter().filter(|n| test(&n.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase())).take(20).cloned());
        if files.len() > before {
            what.push(kind);
        }
    }
    let note = (!what.is_empty()).then(|| format!("The folder also holds {}, which are not shown.", what.join(" and ")));
    (files, note)
}

pub fn read_ch(b: &[u8]) -> Result<ChFile, ReadError> {
    let kind = version(b).ok_or_else(|| ReadError::NotThisFormat("expected an Agilent .ch trace, version 30, 81, 130, 179 or 181".into()))?;
    let h = if kind < 100 { OLD } else { NEW };
    let block = i32::from_be_bytes(bytes(b, 0x108)?);
    let start = usize::try_from(block - 1)
        .ok()
        .and_then(|n| n.checked_mul(512))
        .ok_or_else(|| ReadError::Damaged(format!("impossible data block {block}")))?;
    // The header counts the blocks of 512 bytes in the whole file, give or take one. MassHunter
    // counts points in the same place.
    let blocks = u32::from_be_bytes(bytes(b, 0x116)?) as usize;
    let (raw, sure): (Vec<f64>, bool) = match kind {
        30 | 130 => segments(b, start)?,
        // MassHunter writes a block number here that does not match, while the points never move.
        179 => (b.get(0x1800..).unwrap_or(&[]).chunks_exact(8).map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])).collect(), false),
        _ => (double_differences(b, start)?, false),
    };
    // The run time comes from the header, so missing points would stretch every peak.
    let short = b.len() < blocks.saturating_sub(if sure { 3 } else { 1 }).saturating_mul(512);
    if (short || kind == 179 && b.len() % 8 != 0) && raw.len() != blocks {
        return Err(ReadError::Damaged("the end of the file is missing".into()));
    }
    let time = |at: usize| -> Result<f64, ReadError> {
        let v: [u8; 4] = bytes(b, at)?;
        Ok(if [30, 130].contains(&kind) { i32::from_be_bytes(v) as f64 } else { f32::from_be_bytes(v) as f64 } / 60_000.0)
    };
    let (t0, t1) = (time(0x11A)?, time(0x11E)?);
    let (shift, scale) = (f64::from_be_bytes(bytes(b, h.shift)?), f64::from_be_bytes(bytes(b, h.scale)?));
    if !scale.is_finite() || scale == 0.0 {
        return Err(ReadError::Damaged(format!("unusable scale factor {scale}")));
    }
    let shift = if shift.is_finite() { shift } else { 0.0 };
    let values: Vec<f64> = raw.iter().map(|v| v * scale + shift).collect();
    if values.len() < 2 {
        return Err(ReadError::NotThisFormat("this run holds no points. It may have been stopped before it began".into()));
    }
    if !(t1 > t0) || values.iter().any(|v| !v.is_finite()) {
        return Err(ReadError::Damaged("its times or values make no sense".into()));
    }
    // Not every file has that count, and a small piece can be gone without its telling. A detector
    // takes its points at one of a few speeds, and a file that lost some fits none of them.
    if !sure && raw.len() != blocks && !at_a_known_speed((t1 - t0) * 60_000.0, values.len(), blocks > 0) {
        return Err(ReadError::Damaged(format!("its {} points do not fill its run time of {:.2} minutes at any speed such a detector has, so its end seems to be missing. Copy the file from the instrument again, or export the run as AIA/ANDI (.cdf)", values.len(), t1 - t0)));
    }
    let word = |at| text(b, at, h.wide);
    let name = Some(word(h.name)?).filter(|n| !n.is_empty()).unwrap_or_else(|| "Detector".into());
    let step_min = (t1 - t0) / (values.len() - 1) as f64;
    Ok(ChFile {
        sample: word(h.sample)?,
        operator: word(h.operator)?,
        acquired: word(h.acquired)?,
        method: word(h.method)?,
        software: word(h.software)?,
        signal: Signal { name, units: word(h.units)?, start_min: t0, step_min, values, ..Signal::default() },
    })
}

/// Whether this many points over this many milliseconds lie as far apart as a detector puts them. The
/// two times in a header can be off by one point. `counted` says that the header has a count of blocks,
/// and that it leaves room for a small loss only.
fn at_a_known_speed(ms: f64, points: usize, counted: bool) -> bool {
    // GC detectors and analog boxes in round numbers, LC detectors in halves of 160 points a second.
    // Fluorescence and refractive index detectors take doubles of 6.75 ms, and other makers have their
    // own. Every further speed is one more that half a file could fit by chance, so these need a count.
    let round = [1.0, 2.0, 2.5, 5.0].into_iter().flat_map(|v| (0..6).map(move |k| v * 10f64.powi(k)));
    let halves = [6.25, 10.0, 6.75, 15.0].into_iter().take(if counted { 4 } else { 2 }).flat_map(|v| (0..11).map(move |k| v * (1 << k) as f64));
    round.chain(halves).any(|step| (ms / step - (points as f64 - 1.0)).abs() < 1.6)
}

/// Differences in segments of up to 4095 points. A difference of -32768 marks an absolute 32-bit
/// value that follows it. A zero closes the list, so that a list with one is known to be whole. Only
/// when more zeros follow may they stand where data was.
fn segments(b: &[u8], start: usize) -> Result<(Vec<f64>, bool), ReadError> {
    let mut values = Vec::new();
    let mut level: i64 = 0;
    let mut at = start;
    loop {
        let head = u16::from_be_bytes(bytes(b, at).map_err(|_| ReadError::Damaged("the end of the file is missing".into()))?);
        if head == 0 {
            // A copy that failed part way can leave the rest of the file filled with zeros.
            if b.len() - at > 512 && b[at..].iter().all(|c| *c == 0) {
                return Err(ReadError::Damaged("the end of the file is blank".into()));
            }
            return Ok((values, b.len() - at <= 2));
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
            values.push(level as f64);
        }
    }
}

/// Changes of the slope. A change of 32767 marks an absolute 48-bit value that follows it, and the
/// slope starts again from zero.
fn double_differences(b: &[u8], start: usize) -> Result<Vec<f64>, ReadError> {
    let mut values = Vec::new();
    let (mut level, mut slope) = (0i64, 0i64);
    let mut at = start;
    while at + 2 <= b.len() {
        let step = i16::from_be_bytes(bytes(b, at)?);
        at += 2;
        if step == i16::MAX {
            level = (i16::from_be_bytes(bytes(b, at)?) as i64) << 32 | u32::from_be_bytes(bytes(b, at + 2)?) as i64;
            slope = 0;
            at += 6;
        } else {
            slope += step as i64;
            level += slope;
        }
        values.push(level as f64);
    }
    Ok(values)
}
