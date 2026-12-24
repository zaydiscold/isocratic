//! The peak tables ChemStation leaves beside a run, in `Report.TXT` or `Result.xml`, used to check
//! our results against the instrument software.
use crate::model::{VendorPeak, VendorSignal};

pub fn read(b: &[u8]) -> Vec<VendorSignal> {
    let text = decode(b);
    if text.contains("<ChemStationResult") { read_xml(&text) } else { read_text(&text) }
}

/// Whether two names mean the same detector signal. The same trace is "DAD A, Sig=254,8" in its own
/// file and "DAD1 A, Sig=254,8" in the report.
pub fn same_signal(a: &str, b: &str) -> bool {
    let key = |s: &str| {
        let s: String = s.split(',').next().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
        let kind = s.trim_end_matches(|c: char| c.is_ascii_alphabetic()).trim_end_matches(|c: char| c.is_ascii_digit());
        if kind.is_empty() && s.len() > 1 && s.is_char_boundary(s.len() - 1) {
            // No number: the last letter is the channel.
            let (k, c) = s.split_at(s.len() - 1);
            return format!("{k}1{c}");
        }
        s
    };
    key(a) == key(b)
}

/// Whether this is text of two bytes a letter without the mark that says so, and if the high byte
/// comes first. Every other byte is then zero, and none of the rest.
pub fn wide(b: &[u8]) -> Option<bool> {
    let b = &b[..b.len().min(400) & !1];
    let zeros = |from: usize| b.iter().skip(from).step_by(2).filter(|v| **v == 0).count();
    match (zeros(0), zeros(1), b.len() / 2) {
        (0, z, n) if n >= 20 && z * 10 >= n * 9 => Some(false),
        (z, 0, n) if n >= 20 && z * 10 >= n * 9 => Some(true),
        _ => None,
    }
}

pub fn decode(b: &[u8]) -> String {
    match b {
        [0xFF, 0xFE, rest @ ..] => {
            let u: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        }
        [0xFE, 0xFF, rest @ ..] => {
            let u: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        }
        b if wide(b).is_some() => {
            let high_first = wide(b) == Some(true);
            let u: Vec<u16> = b.chunks_exact(2).map(|c| if high_first { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
            String::from_utf16_lossy(&u)
        }
        // Older instrument computers write one byte per letter, so "µ" and "°" are not UTF-8.
        _ => std::str::from_utf8(b).map_or_else(|_| b.iter().map(|c| *c as char).collect(), String::from),
    }
}

/// The text of the first element with this name.
pub(super) fn inside<'a>(x: &'a str, tag: &str) -> Option<&'a str> {
    let from = x.find(&format!("<{tag}>"))? + tag.len() + 2;
    Some(x[from..from + x[from..].find(&format!("</{tag}>"))?].trim())
}

fn read_xml(text: &str) -> Vec<VendorSignal> {
    text.split("<Signal>").skip(1).filter_map(|s| s.split_once("</Signal>")).map(|(s, _)| VendorSignal {
        description: ["Description", "Title", "Detector"].iter().find_map(|t| inside(s, t).filter(|t| !t.is_empty())).unwrap_or("").to_string(),
        peaks: s.split("<IntegrationResults>").skip(1).enumerate().filter_map(|(i, p)| {
            let num = |t: &str| inside(p, t).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite());
            let baseline = num("TimeStart").zip(num("BaselineStart")).zip(num("TimeEnd").zip(num("BaselineEnd"))).filter(|(a, b)| b.0 > a.0);
            Some(VendorPeak {
                number: i as u32 + 1,
                retention_min: num("RetTime")?,
                kind: inside(p, "PeakType").unwrap_or("").to_string(),
                width_min: num("Width").unwrap_or(0.0),
                area: num("Area")?,
                height: num("Height").unwrap_or(0.0),
                area_percent: num("AreaPercent").unwrap_or(0.0),
                baseline: baseline.map(|(a, b)| [[a.0, a.1], [b.0, b.1]]),
            })
        }).collect(),
    }).collect()
}

fn read_text(text: &str) -> Vec<VendorSignal> {
    let mut out: Vec<VendorSignal> = Vec::new();
    for line in text.lines() {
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
        baseline: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_signal_is_known_by_all_its_names() {
        for (a, b, same) in [("DAD A, Sig=254,8 Ref=off", "DAD1 A, Sig=254,8 Ref=off", true), ("DAD1 A, Sig=254,8", "DAD1 B, Sig=230,8", false), ("FID1A, Front Signal", "FID1 A, Front Signal", true), ("TCD2B, Back", "TCD3 C, Aux", false), ("Detector", "FID1 A, ", false), ("", "", true)] {
            assert_eq!(same_signal(a, b), same, "{a} and {b}");
        }
    }
}
