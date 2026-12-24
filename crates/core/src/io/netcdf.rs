//! AIA/ANDI chromatography files (ASTM E1947), the vendor-neutral export.
//! These are classic netCDF files, versions 1 and 2.
use super::ReadError;
use crate::model::{Signal, VendorPeak};
use std::collections::HashMap;

pub struct Andi {
    pub text: HashMap<String, String>,
    pub signal: Signal,
    pub notes: Vec<String>,
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

/// Text of older programs is not UTF-8, so a "µV" there takes one byte a letter.
fn words(b: &[u8]) -> String {
    std::str::from_utf8(b).map_or_else(|_| b.iter().map(|c| *c as char).collect(), String::from)
}

fn cut() -> ReadError {
    ReadError::Damaged("the file ends too early".into())
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ReadError> {
        let s = self.at.checked_add(n).and_then(|e| self.b.get(self.at..e)).ok_or_else(cut)?;
        self.at += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<usize, ReadError> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().map_err(|_| cut())?) as usize)
    }
    fn name(&mut self) -> Result<String, ReadError> {
        let n = self.u32()?;
        let s = words(self.take(n)?);
        self.take((4 - n % 4) % 4)?;
        Ok(s)
    }
    /// A list starts with a tag and a count. Both are zero when it is empty.
    fn list(&mut self, tag: usize) -> Result<usize, ReadError> {
        let (t, n) = (self.u32()?, self.u32()?);
        match (t, n) {
            (0, 0) => Ok(0),
            (t, n) if t == tag && n <= self.b.len() / 4 => Ok(n),
            _ => Err(ReadError::Damaged("the header does not make sense".into())),
        }
    }
    fn attributes(&mut self) -> Result<HashMap<String, String>, ReadError> {
        let mut out = HashMap::new();
        for _ in 0..self.list(12)? {
            let name = self.name()?;
            let (kind, n) = (self.u32()?, self.u32()?);
            let len = size(kind)?.checked_mul(n).ok_or_else(cut)?;
            let raw = self.take(len)?;
            self.take((4 - len % 4) % 4)?;
            let value = if kind == 2 {
                words(raw).trim_end_matches('\0').trim().to_string()
            } else {
                numbers(raw, kind).first().map(f64::to_string).unwrap_or_default()
            };
            out.insert(name, value);
        }
        Ok(out)
    }
}

fn size(kind: usize) -> Result<usize, ReadError> {
    match kind {
        1 | 2 => Ok(1),
        3 => Ok(2),
        4 | 5 => Ok(4),
        6 => Ok(8),
        _ => Err(ReadError::Damaged(format!("unknown value type {kind}"))),
    }
}

fn numbers(raw: &[u8], kind: usize) -> Vec<f64> {
    match kind {
        1 => raw.iter().map(|b| *b as i8 as f64).collect(),
        3 => raw.chunks_exact(2).map(|c| i16::from_be_bytes([c[0], c[1]]) as f64).collect(),
        4 => raw.chunks_exact(4).map(|c| i32::from_be_bytes([c[0], c[1], c[2], c[3]]) as f64).collect(),
        5 => raw.chunks_exact(4).map(|c| f32::from_be_bytes([c[0], c[1], c[2], c[3]]) as f64).collect(),
        6 => raw.chunks_exact(8).map(|c| f64::from_be_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])).collect(),
        _ => vec![],
    }
}

/// The variables that are used here. A file may hold thousands of others.
const USED: [&str; 17] = [
    "ordinate_values", "raw_data_retention", "actual_sampling_interval", "actual_delay_time", "total_intensity", "scan_acquisition_time",
    "peak_retention_time", "peak_width", "peak_area", "peak_height", "peak_area_percent", "peak_start_detection_code", "peak_stop_detection_code",
    "baseline_start_time", "baseline_stop_time", "baseline_start_value", "baseline_stop_value",
];

pub fn read_cdf(b: &[u8]) -> Result<Andi, ReadError> {
    let wide = match b.get(..4) {
        Some(b"CDF\x01") => false,
        Some(b"CDF\x02") => true,
        Some(b"\x89HDF") => return Err(ReadError::NotThisFormat("netCDF-4 file. Export it as classic AIA/ANDI".into())),
        _ => return Err(ReadError::NotThisFormat("expected a classic netCDF file".into())),
    };
    let mut c = Cursor { b, at: 4 };
    let mut records = c.u32()?;
    let mut dims = vec![];
    for _ in 0..c.list(10)? {
        c.name()?;
        dims.push(c.u32()?);
    }
    let text = c.attributes()?;
    let mut heads = vec![];
    for _ in 0..c.list(11)? {
        let name = c.name()?;
        let mut shape = vec![];
        for _ in 0..c.u32()? {
            shape.push(*dims.get(c.u32()?).ok_or_else(cut)?);
        }
        let (attrs, kind) = (c.attributes()?, c.u32()?);
        c.u32()?;
        let high = if wide { c.u32()? } else { 0 };
        let begin = usize::try_from((high as u64) << 32 | c.u32()? as u64).map_err(|_| cut())?;
        // A length of zero marks the dimension that grows as records are added.
        let grows = shape.first() == Some(&0);
        let len = shape.iter().skip(grows as usize).try_fold(size(kind)?, |n, d| n.checked_mul(*d)).ok_or_else(cut)?;
        heads.push((name, shape, attrs, kind, begin, grows, len));
    }
    // Records are interleaved. Each part is padded to four bytes unless it is the only one.
    let growing: Vec<usize> = heads.iter().filter(|h| h.5).map(|h| h.6).collect();
    let stride = if growing.len() == 1 { growing[0] } else { growing.iter().try_fold(0usize, |n, l| n.checked_add(l.next_multiple_of(4))).ok_or_else(cut)? };
    if records == 0xFFFF_FFFF {
        // A program that wrote as it measured leaves the count open. The length of the file tells it.
        let first = heads.iter().filter(|h| h.5).map(|h| h.4).min().unwrap_or(b.len());
        records = b.len().saturating_sub(first).checked_div(stride).unwrap_or(0);
    }
    let (mut vars, mut texts) = (HashMap::new(), HashMap::new());
    // Variables lie side by side, so together they are never longer than the file.
    let mut room = b.len();
    for (name, shape, attrs, kind, begin, grows, len) in heads {
        let part = |at: usize| at.checked_add(len).and_then(|e| b.get(at..e)).ok_or_else(cut);
        // The last piece first: a file that ends too early is refused before anything is copied, and
        // so is one whose pieces have no length, of which there could be billions.
        if grows && records > 0 {
            if len == 0 {
                return Err(ReadError::Damaged(format!("the records of {name} have no length")));
            }
            part((records - 1).checked_mul(stride).and_then(|o| o.checked_add(begin)).ok_or_else(cut)?)?;
        } else if !grows {
            part(begin)?;
        }
        if !USED.contains(&name.as_str()) {
            continue;
        }
        let whole = if grows { len.checked_mul(records) } else { Some(len) };
        room = whole.and_then(|n| room.checked_sub(n)).ok_or_else(|| ReadError::Damaged("its variables lie on top of each other".into()))?;
        let raw = if grows {
            let mut all = vec![];
            for r in 0..records {
                all.extend_from_slice(part(r.checked_mul(stride).and_then(|o| o.checked_add(begin)).ok_or_else(cut)?)?);
            }
            all
        } else {
            part(begin)?.to_vec()
        };
        if kind == 2 {
            let width = shape.last().copied().filter(|w| *w > 0).unwrap_or(1);
            texts.insert(name, raw.chunks(width).map(|w| words(w).split('\0').next().unwrap_or("").trim().to_string()).collect::<Vec<_>>());
        } else {
            vars.insert(name, (numbers(&raw, kind), attrs));
        }
    }
    let Some((values, attrs)) = vars.remove("ordinate_values") else { return masses(vars, text) };
    // The standard says seconds. Some exporters write minutes and say so, for the file or for one value.
    let per = |n: &str| {
        let unit = vars.get(n).and_then(|v| v.1.get("units")).or_else(|| text.get("retention_unit"));
        if unit.is_some_and(|u| u.to_lowercase().starts_with("min")) { 1.0 } else { 60.0 }
    };
    let one = |n: &str| vars.get(n).and_then(|v| v.0.first()).copied().filter(|v| v.is_finite());
    let scale = attrs.get("scale_factor").and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let offset = attrs.get("add_offset").and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let values: Vec<f64> = values.iter().map(|v| v * scale + offset).collect();
    // Chromeleon marks every export as unevenly sampled and lists the times, even when they are
    // even. Others list uneven times and forget the mark, so listed times always win.
    let uneven = attrs.get("uniform_sampling_flag").is_some_and(|f| f.to_uppercase().starts_with('N'));
    let listed = vars.get("raw_data_retention").map(|v| &v.0).filter(|t| t.len() == values.len() && t.windows(2).all(|w| w[1] >= w[0]) && t.first() < t.last());
    let (start_min, step_min, values, gaps) = if let Some(t) = listed {
        let s = super::trace(t, &values.iter().map(|v| Some(*v)).collect::<Vec<_>>(), per("raw_data_retention"))?;
        (s.start_min, s.step_min, s.values, s.gaps)
    } else if uneven {
        return Err(ReadError::NotThisFormat("this AIA file says that its points are unevenly spaced, and leaves out their times. Export the run again, or as text".into()));
    } else {
        let step = one("actual_sampling_interval").filter(|s| *s > 0.0).ok_or_else(|| ReadError::NotThisFormat("this AIA file does not say how far apart its points are. Export the run again, or as text".into()))?;
        (one("actual_delay_time").unwrap_or(0.0) / per("actual_delay_time"), step / per("actual_sampling_interval"), values, vec![])
    };
    if values.len() < 2 {
        return Err(ReadError::NotThisFormat("the trace in this AIA file is empty. Export the run again".into()));
    }
    if values.iter().any(|v| !v.is_finite()) {
        return Err(ReadError::Damaged("the trace holds values that are not numbers".into()));
    }
    let pick = |n: &str| text.get(n).filter(|s| !s.is_empty()).cloned();
    let some = |n: &str, i: usize| vars.get(n).and_then(|v| v.0.get(i)).copied().filter(|v| v.is_finite());
    let at = |n: &str, i: usize| some(n, i).unwrap_or(0.0);
    let vendor = (0..vars.get("peak_retention_time").map_or(0, |v| v.0.len()))
        .map(|i| VendorPeak {
            number: i as u32 + 1,
            retention_min: at("peak_retention_time", i) / per("peak_retention_time"),
            kind: ["peak_start_detection_code", "peak_stop_detection_code"].iter().filter_map(|n| texts.get(*n)?.get(i).cloned()).collect(),
            width_min: at("peak_width", i) / per("peak_width"),
            area: at("peak_area", i),
            height: at("peak_height", i),
            area_percent: at("peak_area_percent", i),
            baseline: some("baseline_start_time", i).zip(some("baseline_stop_time", i)).zip(some("baseline_start_value", i).zip(some("baseline_stop_value", i))).filter(|((a, b), _)| b > a)
                .map(|((a, b), (u, v))| [[a / per("baseline_start_time"), u], [b / per("baseline_stop_time"), v]]),
        })
        .filter(|p| p.retention_min > 0.0)
        .collect();
    Ok(Andi {
        signal: Signal {
            name: pick("detector_name").or_else(|| pick("detection_method_name")).unwrap_or_else(|| "Detector".into()),
            units: attrs.get("units").cloned().or_else(|| pick("detector_unit")).unwrap_or_else(|| "units".into()),
            start_min, step_min, values, gaps, vendor,
            ..Signal::default()
        },
        text,
        notes: vec![],
    })
}

/// A mass spectrometer's file (ANDI/MS, ASTM E2077) holds a spectrum for every moment and how much
/// arrived in it altogether. That total over time is a chromatogram.
fn masses(mut vars: HashMap<String, (Vec<f64>, HashMap<String, String>)>, mut text: HashMap<String, String>) -> Result<Andi, ReadError> {
    let (Some((mut y, about)), Some((time, clock))) = (vars.remove("total_intensity"), vars.remove("scan_acquisition_time")) else {
        return Err(ReadError::NotThisFormat("this netCDF file holds no chromatogram. Export the run again as AIA/ANDI chromatography".into()));
    };
    // The standard writes -9999 for whatever is not known.
    if time.is_empty() || time.iter().chain(&y).any(|v| *v == -9999.0) {
        return Err(ReadError::NotThisFormat("this file holds mass spectra without their times, so there is no trace to draw".into()));
    }
    let scale = about.get("scale_factor").and_then(|s| s.parse().ok()).unwrap_or(1.0);
    y.iter_mut().for_each(|v| *v *= scale);
    let per = if clock.get("units").is_some_and(|u| u.to_lowercase().starts_with("min")) { 1.0 } else { 60.0 };
    let mut signal = super::drawn(&time, &y, per)?;
    (signal.name, signal.units) = ("TIC".into(), "counts".into());
    for (ours, theirs) in [("injection_date_time_stamp", "experiment_date_time_stamp"), ("sample_name", "experiment_title")] {
        if let Some(v) = text.get(theirs).filter(|v| !v.is_empty()).cloned() {
            text.entry(ours.into()).or_insert(v);
        }
    }
    Ok(Andi { signal, text, notes: vec!["This run comes from a mass spectrometer. The trace is its total ion current, all masses together. The mass spectra are not shown.".into()] })
}
