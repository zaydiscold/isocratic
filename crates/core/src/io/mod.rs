//! File readers. Every reader checks bounds and reports what is wrong with a file.
pub mod agilent_uv;
pub mod chemstation;
pub mod chemstation_report;
pub mod chromeleon;
pub mod clarity;
pub mod ezchrom;
pub mod lzma;
pub mod masslynx;
pub mod mzml;
pub mod netcdf;
pub mod ole;
pub mod openlab;
pub mod shimadzu;
pub mod table;
pub mod unicorn;
pub mod workbook;
pub mod xml;
pub mod zip;
use crate::model::{Hints, Mark, Signal, Spectra};

#[derive(Debug, Clone, PartialEq)]
pub enum ReadError {
    /// The file is not the format this reader handles.
    NotThisFormat(String),
    /// The file is the right format but is cut short or inconsistent.
    Damaged(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::NotThisFormat(m) => f.write_str(m),
            ReadError::Damaged(m) => write!(f, "damaged file: {m}"),
        }
    }
}
impl std::error::Error for ReadError {}

/// One injection as a reader found it.
#[derive(Clone, Debug, Default)]
pub struct Read {
    pub format: &'static str,
    pub sample: String,
    pub acquired: String,
    pub operator: String,
    pub method: String,
    pub signals: Vec<Signal>,
    pub spectra: Option<Spectra>,
    pub marks: Vec<Mark>,
    pub notes: Vec<String>,
    pub hints: Hints,
}

/// A whole number of up to eight bytes, lowest first.
pub(crate) fn le(b: &[u8], at: usize, len: usize) -> Option<usize> {
    let raw = b.get(at..at.checked_add(len)?)?;
    usize::try_from(raw.iter().rev().fold(0u64, |n, v| n << 8 | *v as u64)).ok()
}

/// Why nothing in a file could be read. A file is damaged when a piece of it is gone or broken, and
/// not when it is only laid out in a way we have never seen.
pub(crate) fn none_read(what: &str, bad: &[String], instead: &str) -> ReadError {
    let broken = ["cut short", "missing", "not unpack", "checksum", "damaged", "not numbers", "runs out", "do not close"];
    let text = format!("{what}: {}. {instead}", listed(bad));
    if bad.iter().any(|b| broken.iter().any(|w| b.contains(w))) { ReadError::Damaged(text) } else { ReadError::NotThisFormat(text) }
}

/// A list of things for a sentence: "UV, Cond and pH", shortened when it is long.
pub(crate) fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] if names.len() <= 6 => format!("{} and {last}", first.join(", ")),
        _ => format!("{} and {} more", names[..5].join(", "), names.len() - 5),
    }
}

/// What to say about a run whose points were redrawn.
pub(crate) fn redrawn(s: &Signal) -> String {
    format!("The flow changed during this run, so its points do not lie at even steps of volume. They were redrawn every {} {}, each the mean of the trace around it.", rounded(s.step_min), s.along())
}

/// Three digits that say something.
fn rounded(v: f64) -> String {
    let places = (2 - libm::log10(v.abs()).floor() as i32).clamp(0, 9) as usize;
    format!("{v:.places$}")
}

/// Builds a signal from values and where along the run each was taken, as a column run by volume
/// has it: the steps change with the flow, and stand still when the pump does. True when the points
/// had to be redrawn at even steps.
///
/// The new step is the one that half of the volume was recorded with. A finer one would fill the fast
/// stretches with points nobody measured, which look free of noise. Every new point is the mean of the
/// trace around it, so areas stay what they were.
pub fn along(x: &[f64], y: Vec<f64>) -> Result<(Signal, bool), ReadError> {
    let n = y.len();
    if n < 30 || x.len() != n {
        return Err(ReadError::NotThisFormat(format!("this table has only {n} rows, which is too few for a trace")));
    }
    if x.iter().chain(&y).any(|v| !v.is_finite()) {
        return Err(ReadError::Damaged("the trace holds values that are not numbers".into()));
    }
    // Rounding in the file can take a pump at rest back by a hair.
    let hair = 1e-6 * x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mut x = x.to_vec();
    for i in 1..n {
        if x[i] < x[i - 1] {
            if x[i - 1] - x[i] > hair {
                return Err(ReadError::NotThisFormat("the volumes in this file do not keep increasing. Sort it by volume, lowest first, and open it again".into()));
            }
            x[i] = x[i - 1];
        }
    }
    let whole = x[n - 1] - x[0];
    if whole <= 0.0 {
        return Err(ReadError::NotThisFormat("the volume never increases in this file".into()));
    }
    if is_even(&x) {
        return Ok((Signal { start_min: x[0], step_min: whole / (n - 1) as f64, values: y, ..Signal::default() }, false));
    }
    let mut gaps: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.0).collect();
    gaps.sort_by(f64::total_cmp);
    let mut sum = 0.0;
    let usual = gaps.iter().find(|g| { sum += **g; sum >= whole / 2.0 }).copied().unwrap_or(whole);
    let m = ((whole / usual).round() as usize).clamp(29, 2 * n) + 1;
    let step = whole / (m - 1) as f64;
    // The area under the trace up to each point, and from there up to any place in between.
    let mut area = vec![0.0; n];
    for i in 1..n {
        area[i] = area[i - 1] + (x[i] - x[i - 1]) * (y[i] + y[i - 1]) / 2.0;
    }
    let mut k = 0;
    let mut up_to = |t: f64| {
        while k + 2 < n && x[k + 1] <= t {
            k += 1;
        }
        let (gap, d) = (x[k + 1] - x[k], t - x[k]);
        area[k] + if gap > 0.0 { d * (y[k] + (y[k + 1] - y[k]) * d / gap / 2.0) } else { 0.0 }
    };
    let mut from = up_to(x[0]);
    let mut at = x[0];
    let values = (0..m).map(|i| {
        let next = (x[0] + (i as f64 + 0.5) * step).min(x[n - 1]);
        let to = up_to(next);
        let mean = (to - from) / (next - at);
        (from, at) = (to, next);
        mean
    }).collect();
    Ok((Signal { start_min: x[0], step_min: step, values, ..Signal::default() }, true))
}

/// Builds a signal from times and values as they stand in a file. Everything after this relies on
/// evenly spaced points. Values that are missing, and rows that are missing altogether, are bridged
/// with a straight line and listed in `gaps`. `per` is how many units of time make a minute.
pub fn trace(time: &[f64], y: &[Option<f64>], per: f64) -> Result<Signal, ReadError> {
    drawn(time, &y.iter().map(|v| v.unwrap_or(f64::NAN)).collect::<Vec<_>>(), per)
}

/// The most points that may be drawn into the gaps of one trace.
const BRIDGED: f64 = 5e6;

/// The same, where a missing value is not a number.
pub fn drawn(time: &[f64], y: &[f64], per: f64) -> Result<Signal, ReadError> {
    if time.len() != y.len() || time.iter().any(|t| !t.is_finite()) {
        return Err(ReadError::Damaged("the times and the signal do not match".into()));
    }
    if time.windows(2).any(|w| w[1] < w[0]) || time.first() >= time.last() {
        return Err(ReadError::NotThisFormat("the times in this file do not keep increasing. Check its time column, or export the run again".into()));
    }
    // Squares of anything beyond this no longer fit a number, and no detector comes near it.
    if let Some(v) = y.iter().find(|v| v.abs() > 1e100) {
        return Err(ReadError::Damaged(format!("the signal holds {v:e}, which no detector gives. Take that row out, or export the run again")));
    }
    let mut steps: Vec<f64> = time.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.0).collect();
    let mid = steps.len() / 2;
    let usual = *steps.select_nth_unstable_by(mid, f64::total_cmp).1;
    // Times may be rounded so far that the middle step is not the pace. The mean of all ordinary ones is.
    let (sum, count) = time.windows(2).map(|w| w[1] - w[0]).filter(|g| *g <= 2.5 * usual).fold((0.0, 0.0), |(s, n), g| (s + g, n + 1.0));
    let pace = sum / f64::max(count, 1.0);
    // One row missing here and there is a step of twice the usual length. Where many steps are that
    // long, the detector took its time instead.
    let twice = |i: usize| {
        let step = |i: usize| (time[i] - time[i - 1]) / usual;
        i > 1 && i + 1 < time.len() && (1.8..2.5).contains(&step(i)) && (0.8..1.2).contains(&step(i - 1)) && (0.8..1.2).contains(&step(i + 1))
    };
    let single = (2..time.len()).filter(|i| twice(*i)).count() * 200 <= time.len();
    let (mut t, mut v, mut gaps) = (Vec::with_capacity(time.len()), Vec::with_capacity(time.len()), vec![]);
    let (mut last, mut bridged): (Option<usize>, f64) = (None, 0.0);
    for i in (0..time.len()).filter(|i| y[*i].is_finite()) {
        let now = y[i];
        if let Some(k) = last {
            let (t0, v0) = (time[k], y[k]);
            let across = |x: f64| if time[i] > t0 { v0 + (now - v0) * (x - t0) / (time[i] - t0) } else { now };
            if i > k + 1 {
                // The times are there, their values are not.
                gaps.push([t0 / per, time[i] / per]);
                for x in &time[k + 1..i] {
                    t.push(*x);
                    v.push(across(*x));
                }
            } else {
                // One long step among ordinary ones, or two or three: rows are missing. A detector
                // that changes its rate takes many long steps in a row.
                let step = time[i] - t0;
                let long = |j: usize| time[j] - time[j - 1] > 0.4 * step;
                let beside = (k.saturating_sub(2).max(1)..=k).chain(i + 1..(i + 4).min(time.len())).filter(|j| long(*j)).count();
                let extra = (step / pace).round();
                if (step > 2.5 * usual && beside <= 2 || single && twice(i)) && extra < 1e6 && bridged + extra < BRIDGED {
                    bridged += extra;
                    gaps.push([t0 / per, time[i] / per]);
                    for m in 1..extra as usize {
                        let x = t0 + step * m as f64 / extra;
                        t.push(x);
                        v.push(across(x));
                    }
                }
            }
        }
        t.push(time[i]);
        v.push(now);
        last = Some(i);
    }
    if v.len() < 30 {
        return Err(ReadError::NotThisFormat(format!("this file has only {} points, which is too few for a trace. It may be a list of peaks", v.len())));
    }
    let (start, step, values) = even(&t, v)?;
    Ok(Signal { name: "Signal".into(), units: "units".into(), start_min: start / per, step_min: step / per, values, gaps, ..Signal::default() })
}

/// Whether times are evenly spaced apart from rounding in the file.
fn is_even(time: &[f64]) -> bool {
    let n = time.len();
    let step = (time[n - 1] - time[0]) / (n - 1) as f64;
    let least = time.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.0).fold(f64::MAX, f64::min);
    // Repeated times mean the file rounds them to something coarser than the spacing.
    let rounded = if time.windows(2).any(|w| w[1] == w[0]) { least } else { 0.0 };
    if !time.iter().enumerate().all(|(i, t)| (t - time[0] - step * i as f64).abs() <= 0.75 * step.max(rounded)) {
        return false;
    }
    // Rounding goes up and down from one time to the next. A pace that changes for a while adds up
    // over the width of a peak, and would change its area by as much.
    let grain = [1.0, 0.1, 0.01, 0.001, 1e-4, 1e-5, 1e-6].into_iter().find(|g| time.iter().all(|t| ((t / g).round() - t / g).abs() < 1e-3)).unwrap_or(0.0);
    let loose = 1.01 * grain.max(rounded) + 0.35 * step;
    [8, 24].into_iter().all(|w| time.windows(w + 1).all(|v| (v[w] - v[0] - step * w as f64).abs() <= loose))
}

/// The first time, the spacing and the values on evenly spaced times. Times that are even apart
/// from rounding in the file leave the values alone. Truly uneven ones are drawn onto the finer
/// spacing, so no part of the run loses detail.
fn even(time: &[f64], y: Vec<f64>) -> Result<(f64, f64, Vec<f64>), ReadError> {
    let n = time.len();
    if n < 2 || y.len() != n || time.iter().chain(&y).any(|v| !v.is_finite()) {
        return Err(ReadError::Damaged("the trace is empty or holds values that are not numbers".into()));
    }
    let whole = time[n - 1] - time[0];
    if whole <= 0.0 || time.windows(2).any(|w| w[1] < w[0]) {
        return Err(ReadError::NotThisFormat("the times in this file do not keep increasing. Check its time column, or export the run again".into()));
    }
    if is_even(time) {
        return Ok((time[0], whole / (n - 1) as f64, y));
    }
    let mut gaps: Vec<f64> = time.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.0).collect();
    let tenth = gaps.len() / 10;
    let fine = *gaps.select_nth_unstable_by(tenth, f64::total_cmp).1;
    let m = ((whole / fine).round() as usize).clamp(n, 4 * n);
    let step = whole / (m - 1) as f64;
    let mut k = 0;
    let values = (0..m).map(|i| {
        let t = time[0] + step * i as f64;
        while k + 2 < n && time[k + 1] < t {
            k += 1;
        }
        let gap = time[k + 1] - time[k];
        if gap > 0.0 { y[k] + (y[k + 1] - y[k]) * ((t - time[k]) / gap).clamp(0.0, 1.0) } else { y[k + 1] }
    }).collect();
    Ok((time[0], step, values))
}
