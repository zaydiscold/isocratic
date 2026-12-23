//! File readers. Every reader checks bounds and reports what is wrong with a file.
pub mod agilent_uv;
pub mod chemstation;
pub mod chemstation_report;
pub mod netcdf;
pub mod openlab;
pub mod table;
use crate::model::Signal;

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

/// Builds a signal from times and values as they stand in a file. Everything after this relies on
/// evenly spaced points. Values that are missing, and rows that are missing altogether, are bridged
/// with a straight line and listed in `gaps`. `per` is how many units of time make a minute.
pub fn trace(time: &[f64], y: &[Option<f64>], per: f64) -> Result<Signal, ReadError> {
    if time.len() != y.len() || time.iter().any(|t| !t.is_finite()) {
        return Err(ReadError::Damaged("the times and the signal do not match".into()));
    }
    if time.windows(2).any(|w| w[1] < w[0]) || time.first() >= time.last() {
        return Err(ReadError::Damaged("the time column does not keep increasing".into()));
    }
    let mut steps: Vec<f64> = time.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.0).collect();
    let mid = steps.len() / 2;
    let usual = *steps.select_nth_unstable_by(mid, f64::total_cmp).1;
    let (mut t, mut v, mut gaps) = (Vec::with_capacity(time.len()), Vec::with_capacity(time.len()), vec![]);
    let mut last: Option<usize> = None;
    for i in (0..time.len()).filter(|i| y[*i].is_some_and(f64::is_finite)) {
        let now = y[i].unwrap_or(0.0);
        if let Some(k) = last {
            let (t0, v0) = (time[k], y[k].unwrap_or(0.0));
            let across = |x: f64| if time[i] > t0 { v0 + (now - v0) * (x - t0) / (time[i] - t0) } else { now };
            if i > k + 1 {
                // The times are there, their values are not.
                gaps.push([t0 / per, time[i] / per]);
                for x in &time[k + 1..i] {
                    t.push(*x);
                    v.push(across(*x));
                }
            } else {
                // One long step between two ordinary ones: rows are missing. A detector that
                // changes its rate takes many long steps in a row.
                let step = time[i] - t0;
                let beside = [k.checked_sub(1).map(|p| t0 - time[p]), time.get(i + 1).map(|n| n - time[i])];
                let extra = (step / usual).round();
                if step > 2.5 * usual && beside.iter().flatten().all(|b| step > 2.5 * b) && extra < 1e6 {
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
        return Err(ReadError::Damaged(format!("only {} points, which is too few for a trace. This may be a peak table", v.len())));
    }
    let (start, step, values) = even(&t, v)?;
    Ok(Signal { name: "Signal".into(), units: "units".into(), start_min: start / per, step_min: step / per, values, gaps, ..Signal::default() })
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
        return Err(ReadError::Damaged("the time column does not keep increasing".into()));
    }
    let step = whole / (n - 1) as f64;
    let mut gaps: Vec<f64> = time.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.0).collect();
    // Repeated times mean the file rounds them to something coarser than the spacing.
    let rounded = if gaps.len() < n - 1 { gaps.iter().cloned().fold(f64::MAX, f64::min) } else { 0.0 };
    if time.iter().enumerate().all(|(i, t)| (t - time[0] - step * i as f64).abs() <= 0.75 * step.max(rounded)) {
        return Ok((time[0], step, y));
    }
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
