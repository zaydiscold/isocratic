//! The peak tables in a ChemStation `Report.TXT`, used to check our results
//! against the instrument software.
use crate::model::{VendorPeak, VendorSignal};

pub fn decode(b: &[u8]) -> String {
    match b {
        [0xFF, 0xFE, rest @ ..] => {
            let u: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        }
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}

pub fn read_report(b: &[u8]) -> Vec<VendorSignal> {
    let mut out: Vec<VendorSignal> = Vec::new();
    for line in decode(b).lines() {
        let line = line.trim();
        if let Some((_, what)) = line.strip_prefix("Signal ").and_then(|r| r.split_once(": ")) {
            // A long table repeats its heading on the next page.
            if out.last().map(|s| s.description.as_str()) != Some(what.trim()) {
                out.push(VendorSignal { description: what.trim().to_string(), peaks: vec![] });
            }
            continue;
        }
        if let (Some(p), Some(s)) = (peak(line), out.last_mut()) {
            s.peaks.push(p);
        }
    }
    out
}

fn peak(line: &str) -> Option<VendorPeak> {
    let f: Vec<&str> = line.split_whitespace().collect();
    // The type can be split by a space, for example "BV R".
    let n = f.len();
    if !(7..=8).contains(&n) || !f[2].starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    let num = |i: usize| f[i].parse::<f64>().ok();
    Some(VendorPeak {
        number: f[0].parse().ok()?,
        retention_min: num(1)?,
        kind: f[2..n - 4].join(" "),
        width_min: num(n - 4)?,
        area: num(n - 3)?,
        height: num(n - 2)?,
        area_percent: num(n - 1)?,
    })
}
