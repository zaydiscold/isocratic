//! Shimadzu LabSolutions data files, .lcd and .gcd: the detector traces and diode-array spectra.
//!
//! Every detector channel has a stream of its own. A .gcd holds plain 64-bit numbers. A .lcd holds
//! differences of one to four bytes, in groups that start from an absolute value. Spectra are packed
//! the same way, one record per moment, along the wavelengths.
use super::{chemstation_report::decode, le, listed, none_read, ole::Ole, table::role, xml, Read, ReadError};
use crate::model::{Signal, Spectra};

const RAW: &str = "LSS Raw Data";
const HOME: &str = "PDA 3D Raw Data";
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
    // Older versions write 00-00-F0-3F.
    let t = xml::text(x, tag)?.replace('-', "");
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

/// The unit an axis is shown in, and what one of it is worth in stored counts.
fn shown(axis: &str) -> Option<(f64, String)> {
    let id = xml::attribute(axis, "DUS")?;
    let unit = xml::each(axis, "US").find(|u| xml::attribute(u, "ID").as_ref() == Some(&id))?;
    Some((hex_double(unit, "VF").filter(|v| *v != 0.0)?, named(axis, unit)?))
}

/// The name of a unit. LabSolutions translates it: on a Greek computer mAU is written with the Greek
/// letter for m, which looks like the sign for a millionth. What it is worth beside the plain unit
/// in the same list cannot be mistaken.
fn named(axis: &str, unit: &str) -> Option<String> {
    let name = xml::text(unit, "Unit")?;
    if name.is_ascii() {
        return Some(name);
    }
    let sure = xml::each(axis, "US").find_map(|u| {
        let plain = xml::text(u, "Unit").filter(|n| n == "AU" || n == "V")?;
        let times = hex_double(u, "VF")? / hex_double(unit, "VF").filter(|v| *v != 0.0)?;
        let part = [(1.0, ""), (1e3, "m"), (1e6, "\u{b5}")].iter().find(|p| (times / p.0 - 1.0).abs() < 1e-9)?.1;
        Some(format!("{part}{plain}"))
    });
    Some(sure.unwrap_or(name))
}

/// A whole spectrum for every moment. The file says how its counts become absorbance, how many
/// milliseconds lie between two spectra and where each diode stands. Those are not evenly spaced.
fn spectra(o: &Ole) -> Result<Option<Spectra>, &'static str> {
    if o.size(&[HOME, "3D Raw Data"]) == 0 {
        return Ok(None);
    }
    let part = |name: &str| o.stream(&[HOME, name]).map_err(|_| "part of the file is missing");
    let (raw, table, status) = (part("3D Raw Data")?, part("Wavelength Table")?, part("Status")?);
    let about = document(&part("3D Data Item")?);
    // Older versions keep the description only as text within the text.
    let inner = xml::text(&about, "DataItem").unwrap_or_default();
    let item = xml::each(&about, "DII").next().or_else(|| xml::each(&inner, "DII").next()).ok_or("the file does not describe them")?;
    let axis = |id: &str| xml::each(item, "Axis").find(|a| xml::attribute(a, "ID").as_deref() == Some(id)).and_then(shown);
    let (unit, units) = axis("0").ok_or("the file does not say how its counts become a signal")?;
    // What one nm is worth stands beside the spectra, and in newer versions among the axes as well.
    let nm = hex_double(&about, "WLS").filter(|v| *v > 0.0).ok_or("the file does not say where its wavelengths lie")?;
    let factor = hex_double(item, "CF").filter(|f| *f != 0.0).ok_or("the file does not say how its counts become a signal")?;
    let every = le(&status, 24, 4).filter(|e| (1..=60_000).contains(e) && xml::number(item, "Rate") == Some(*e as f64)).ok_or("the file does not say how far apart they are")?;
    if axis("2").is_some_and(|a| a.0 != nm) || hex_double(item, "DLT").is_some_and(|d| d != 0.0) {
        return Err("they are stored in a way this version does not know");
    }
    let (times, n) = (le(&status, 4, 4).unwrap_or(0), le(&table, 0, 4).unwrap_or(0));
    let nms: Vec<f64> = (0..n.min(table.len() / 4)).map_while(|j| Some(le(&table, 4 + 4 * j, 4)? as f64 / nm)).collect();
    if times < 2 || n < 2 || nms.len() != n || nms.windows(2).any(|w| w[1] <= w[0]) || nms[0] < 100.0 || nms[n - 1] > 2000.0 {
        return Err("their times or wavelengths make no sense");
    }
    let (mut values, mut at, mut rows) = (vec![], 0, 0);
    while at < raw.len() {
        // The stated size counts the head of the record too.
        let end = le(&raw, at + 12, 4).filter(|size| *size > 24).and_then(|size| at.checked_add(size)).ok_or("they are cut short")?;
        let (_, y) = counts(raw.get(at..end).ok_or("they are cut short")?)?;
        if y.len() != n {
            return Err("their number of wavelengths changes on the way");
        }
        values.extend(y.iter().map(|v| (v * factor / unit) as f32));
        (at, rows) = (end, rows + 1);
    }
    if rows != times || values.iter().any(|v| !v.is_finite()) {
        return Err("they are cut short, or hold values that are not numbers");
    }
    let step_nm = (nms[n - 1] - nms[0]) / (n - 1) as f64;
    let even = nms.iter().enumerate().all(|(j, v)| (v - nms[0] - step_nm * j as f64).abs() < 0.01 * step_nm);
    Ok(Some(Spectra { units, start_min: 0.0, step_min: every as f64 / 60_000.0, times, start_nm: nms[0], step_nm, wavelengths: n, values, nms: if even { vec![] } else { nms }, ..Spectra::default() }))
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
    if !o.has(&[RAW]) && !o.has(&[HOME]) {
        return Err(ReadError::NotThisFormat(if o.has(&["LC Raw Data"]) || o.has(&["GC Raw Data"]) {
            format!("this file comes from an older Shimadzu program, whose layout this version does not read. {EXPORT}")
        } else if o.has(&["Detector Trace Handler"]) || o.has(&["Chrom Header"]) {
            "this is a run of EZChrom or Agilent OpenLab EZChrom (.dat), whose layout this version does not read. In EZChrom, export the run as text (.asc) or AIA (.cdf) and open that".into()
        } else if o.has(&["MethodSubtree"]) && o.has(&["SampleSubtree"]) {
            "this is a run of a SCIEX mass spectrometer (.wiff), which this version does not read. Export the chromatogram as text, time and signal, and open that".into()
        } else if o.has(&["Workbook"]) {
            "this is an Excel workbook of the old kind (.xls). Save it as .xlsx or CSV and open that".into()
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
            Ok(Signal { units: named(axis, units).unwrap_or_else(|| "units".into()), start_min: (delay + step) as f64 / 60_000.0, step_min: step as f64 / 60_000.0, values, ..Signal::default() })
        })();
        match made {
            Ok(s) => out.signals.push(Signal { name, ..s }),
            Err(why) => bad.push(format!("{name} ({why})")),
        }
    }
    match spectra(&o) {
        Ok(s) => out.spectra = s,
        Err(why) => bad.push(format!("the diode-array spectra ({why})")),
    }
    let more = unread(&about);
    if out.signals.is_empty() && out.spectra.is_none() {
        return Err(if !bad.is_empty() {
            none_read("nothing in this file can be read", &bad, EXPORT)
        } else if !more.is_empty() {
            ReadError::NotThisFormat(format!("this file holds {}, and no single-wavelength trace. {EXPORT}", more.join(" and ")))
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
fn unread(about: &str) -> Vec<&'static str> {
    let mut out = vec![];
    if xml::number(about, "ms_data").is_some_and(|v| v != 0.0) {
        out.push("mass spectra");
    }
    out
}
