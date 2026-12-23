//! Shimadzu LabSolutions data files, .lcd and .gcd: the detector traces.
//!
//! Every detector channel has a stream of its own. A .gcd holds plain 64-bit numbers. A .lcd holds
//! differences of one to four bytes, in groups that start from an absolute value.
use super::{chemstation_report::decode, le, listed, ole::Ole, table::role, xml, Read, ReadError};
use crate::model::Signal;

const RAW: &str = "LSS Raw Data";
/// How to get at the numbers when this reader cannot.
const EXPORT: &str = "In LabSolutions, choose File, Export Data, Export Data as ASCII, or save it as AIA, and open that";

fn double(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?)).filter(|v| v.is_finite())
}

/// The documents in a stream. A stream starts with bytes that are not text, and can hold several.
fn document(b: &[u8]) -> String {
    b.iter().position(|c| *c == b'<').map_or(String::new(), |i| decode(&b[i..]))
}

/// LabSolutions writes text as the hexadecimal codes of its letters, and some numbers likewise.
fn coded(x: &str, tag: &str) -> Option<String> {
    let t = xml::text(x, tag)?;
    let Some(hex) = t.strip_prefix("@StoX@") else { return Some(t) };
    let raw: Option<Vec<u8>> = hex.as_bytes().chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
    Some(decode(&raw?).trim().to_string()).filter(|t| !t.is_empty())
}

fn hex_double(x: &str, tag: &str) -> Option<f64> {
    let t = xml::text(x, tag)?;
    let raw: Option<Vec<u8>> = t.as_bytes().chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
    double(&raw?, 0)
}

/// The counts of one channel, and how many milliseconds lie between them.
fn counts(b: &[u8]) -> Result<(usize, Vec<f64>), &'static str> {
    let word = |at| le(b, at, 4).ok_or("it is cut short");
    let (label, step, n) = (word(0)?, word(4)?, word(8)?);
    if label != 17234 || step == 0 || step > 60_000 {
        return Err("it is stored in a way this version does not know");
    }
    let body = b.get(24..).ok_or("it is cut short")?;
    if n > body.len() {
        return Err("it is cut short");
    }
    // Packed points take four bytes at most.
    if body.len() == 8 * n {
        let y: Option<Vec<f64>> = (0..n).map(|i| double(body, 8 * i)).collect();
        return Ok((step, y.ok_or("it is cut short, or holds values that are not numbers")?));
    }
    let (mut y, mut at) = (Vec::with_capacity(n), 0);
    while y.len() < n {
        let len = le(body, at, 2).ok_or("it is cut short")?;
        let group = body.get(at + 2..at + 2 + len).filter(|_| len > 0).ok_or("it is cut short")?;
        if le(body, at + 2 + len, 2) != Some(len) {
            return Err("its groups of points do not close");
        }
        let (mut i, mut level) = (0, 0i64);
        while i < len {
            let top = group[i] >> 4;
            // A marker about the next point, not a value.
            if top == 8 || top == 9 {
                i += 1;
                continue;
            }
            if top > 9 {
                return Err("it is stored in a way this version does not know");
            }
            let wide = (top / 2 + 1) as usize;
            let raw = group.get(i..i + wide).ok_or("a point runs out of its group")?;
            let bits = 8 * wide as u32 - 4;
            let v = raw.iter().fold(0i64, |v, c| v << 8 | *c as i64) & ((1 << bits) - 1);
            level += if top % 2 == 1 { v - (1 << bits) } else { v };
            y.push(level as f64);
            i += wide;
        }
        at += len + 4;
    }
    if y.len() != n {
        return Err("it holds more points than it says");
    }
    Ok((step, y))
}

/// When the run was made, from the clock Windows keeps. That one runs in world time. The time zone in
/// the file ignores summer time, so it is of no use here.
fn moment(x: &str) -> Option<String> {
    let half = |t: &str| Some(xml::text(x, t)?.parse::<i64>().ok()? as u32 as u64);
    let since_1601 = (half("dwHighDateTime")? << 32 | half("dwLowDateTime")?) / 10_000_000;
    let s = i64::try_from(since_1601).ok()? - 11_644_473_600;
    let (days, rest) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // From a count of days to a date, with years that start in March.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + (m <= 2) as i64;
    (s > 0).then(|| format!("{year}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", rest / 3600, rest / 60 % 60, rest % 60))
}

pub fn read(b: &[u8]) -> Result<Read, ReadError> {
    let o = Ole::read(b)?;
    if !o.has(&[RAW]) {
        return Err(ReadError::NotThisFormat(if o.has(&["LC Raw Data"]) || o.has(&["GC Raw Data"]) {
            format!("this file comes from an older Shimadzu program, whose layout this version does not read. {EXPORT}")
        } else if o.has(&["Workbook"]) {
            "this is an Excel workbook. Save the sheet as CSV and open that".into()
        } else {
            "this file type is not supported yet. Export the run as AIA/ANDI (.cdf) or CSV".into()
        }));
    }
    let about = o.stream(&["File Property"]).map(|b| document(&b)).unwrap_or_default();
    let mut out = Read {
        format: "Shimadzu LabSolutions",
        sample: coded(&about, "smpl_name").unwrap_or_default(),
        operator: coded(&about, "operator_name").unwrap_or_default(),
        method: coded(&about, "methodfile").map(|m| m.rsplit('\\').next().unwrap_or(&m).to_string()).unwrap_or_default(),
        acquired: moment(&about).unwrap_or_default(),
        ..Read::default()
    };
    out.hints.role = coded(&about, "smpl_type").and_then(|t| role(&t));
    let items = o.stream(&[RAW, "2D Data Item"]).map(|b| document(&b)).unwrap_or_default();
    let status = o.stream(&[RAW, "Chromatogram Status"]).unwrap_or_default();
    let mut bad = vec![];
    for ch in 1..=64 {
        let stream = format!("Chromatogram Ch{ch}");
        if o.size(&[RAW, &stream]) == 0 {
            continue;
        }
        let item = xml::each(&items, "DII").find(|d| xml::text(d, "DK").as_deref() == Some("0") && xml::number(d, "CN") == Some(ch as f64)).unwrap_or("");
        let label = xml::text(item, "ATN").and_then(|l| Some(l.split_once('(')?.1.trim_end_matches([')', ']']).to_string()));
        let module = xml::text(item, "DSN");
        let mut name = match (label, module) {
            // A gas chromatograph calls its detectors Ch1 and Ch2. The module says more.
            (Some(l), Some(m)) if l.strip_prefix("Ch").is_some_and(|n| n.parse::<u8>().is_ok()) => m,
            (Some(l), _) => l,
            (None, Some(m)) => m,
            _ => format!("Channel {ch}"),
        };
        if let Some(w) = xml::text(item, "ADN") {
            name = format!("{name}, {}", w.strip_suffix("nm").map_or(w.clone(), |n| format!("{} nm", n.trim())));
        }
        let made = (|| {
            let (step, y) = counts(&o.stream(&[RAW, &stream]).map_err(|_| "part of the file is missing")?)?;
            let at = 64 * (ch - 1);
            let (delay, factor, unit) = le(&status, at + 12, 4).zip(double(&status, at + 16)).zip(double(&status, at + 32)).map(|((d, f), u)| (d, f, u)).filter(|(_, f, u)| *f != 0.0 && *u != 0.0).ok_or("the file does not say how its counts become a signal")?;
            // The same two factors stand in the list of detectors. When the lists disagree nobody knows which is right.
            let same = |a: Option<f64>, b: f64| a.is_none_or(|a| (a - b).abs() <= 1e-6 * b.abs());
            let axis = xml::each(item, "Axis").next().unwrap_or("");
            let units = xml::attribute(axis, "DUS").and_then(|id| xml::each(axis, "US").find(|u| xml::attribute(u, "ID").as_ref() == Some(&id))).unwrap_or("");
            if !same(hex_double(item, "CF"), factor) || !same(hex_double(units, "VF"), unit) {
                return Err("the file gives two different scales for it");
            }
            if y.len() < 30 {
                return Err("it has too few points for a trace");
            }
            let values: Vec<f64> = y.iter().map(|v| v * factor / unit).collect();
            if values.iter().any(|v| !v.is_finite()) {
                return Err("it holds values that are not numbers");
            }
            Ok(Signal { units: xml::text(units, "Unit").unwrap_or_else(|| "units".into()), start_min: (delay + step) as f64 / 60_000.0, step_min: step as f64 / 60_000.0, values, ..Signal::default() })
        })();
        match made {
            Ok(s) => out.signals.push(Signal { name, ..s }),
            Err(why) => bad.push(format!("{name} ({why})")),
        }
    }
    let more = unread(&o, &about);
    if out.signals.is_empty() {
        return Err(if !bad.is_empty() {
            ReadError::Damaged(format!("no trace in this file can be read: {}. {EXPORT}", listed(&bad)))
        } else if !more.is_empty() {
            ReadError::NotThisFormat(format!("this file holds {}, and no single-wavelength trace. {EXPORT}. Diode-array runs export single wavelengths once they are added as channels", more.join(" and ")))
        } else {
            ReadError::NotThisFormat("this file holds no detector trace. It may be a method or a run that never started".into())
        });
    }
    if !bad.is_empty() {
        out.notes.push(format!("Left out: {}.", listed(&bad)));
    }
    if !more.is_empty() {
        out.notes.push(format!("The file also holds {}, which are not shown.", more.join(" and ")));
    }
    Ok(out)
}

/// What else is in the file. A reader for one of these takes its line away.
fn unread(o: &Ole, about: &str) -> Vec<&'static str> {
    let mut out = vec![];
    if o.size(&["PDA 3D Raw Data", "3D Raw Data"]) > 0 {
        out.push("diode-array spectra");
    }
    if xml::number(about, "ms_data").is_some_and(|v| v != 0.0) {
        out.push("mass spectra");
    }
    out
}
