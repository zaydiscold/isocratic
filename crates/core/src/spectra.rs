//! Diode-array spectra: the picture, one spectrum, one wavelength, and whether a peak is even.
//!
//! Evenness asks one question of a peak: does its spectrum keep one shape from front to tail? How
//! the numbers come about is written down in `docs/spectra.md`.
use crate::{engine::Engine, io, model::{Band, Run, Signal, Spectra}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::borrow::Cow;

/// The part of the spectrum a peak is judged by, in nm. Below it solvents absorb.
const JUDGED: [f64; 2] = [230.0, 450.0];
/// How many times the noise a mismatch may be: up to the first is even, above the second is mixed.
const LIMITS: [f64; 2] = [2.0, 4.0];
/// Where noise alone would give more mismatch than this, in percent, the test says nothing.
const LOST: f64 = 15.0;
/// A peak found in the spectra has to stand this many times above the noise.
const CLEAR: f64 = 60.0;
/// How the trace of a file that holds only spectra is announced.
const ALONE: &str = "The file holds only spectra.";
/// What no test of this kind can see. Belongs beside every verdict.
pub const BLIND: &str = "This cannot see a second substance with the same spectrum, or one that comes out exactly together with the first.";

/// Answers the operations of this part, or nothing when `op` is not one of them.
pub fn call(engine: &mut Engine, op: &str, params: &Value, _data: &[u8]) -> Option<Result<Value, String>> {
    Some(match op {
        "highest" => ask(engine, params, highest),
        "picture" => ask(engine, params, picture),
        "spectrum" => ask(engine, params, spectrum),
        "evenness" => ask(engine, params, evenness),
        "band" => ask(engine, params, |s, blank, p| {
            let s = take_away(s, blank)?;
            band(&s, read(p)?).map(|b| json!(b))
        }),
        "bands" => set_bands(engine, params),
        _ => return None,
    })
}

fn read<T: serde::de::DeserializeOwned>(p: &Value) -> Result<T, String> {
    serde_json::from_value(p.clone()).map_err(|e| e.to_string())
}

type Work = fn(&Spectra, Option<&Run>, &Value) -> Result<Value, String>;
/// Finds the run, and the blank run whose spectra are to be taken away when one is named.
fn ask(engine: &Engine, params: &Value, work: Work) -> Result<Value, String> {
    let run = engine.run(&params["run"])?;
    let s = run.spectra.as_ref().ok_or_else(|| format!("{} holds no spectra", run.file))?;
    let blank = if params["blank"].is_null() { None } else { Some(engine.run(&params["blank"])?) };
    let mut p = params.clone();
    if let Some(o) = p.as_object_mut() {
        o.remove("run");
        o.remove("blank");
    }
    work(s, blank, &p)
}

// Reading ---------------------------------------------------------------

/// Brings a run that was just read into order: a table with one column per wavelength becomes
/// spectra, and a run with spectra alone gets a trace, so that everything else works on it.
pub fn settle(run: &mut Run) {
    if run.spectra.is_none() {
        gather(run);
    }
    let Some(s) = &run.spectra else { return };
    if s.times < 2 || s.wavelengths < 2 || !(s.step_min > 0.0) || !(s.step_nm > 0.0) || s.times.checked_mul(s.wavelengths) != Some(s.values.len()) || !(s.nms.is_empty() || s.nms.len() == s.wavelengths && s.nms.windows(2).all(|w| w[1] > w[0])) {
        run.spectra = None;
        run.notes.push("The spectra in this file are incomplete and were left out.".into());
        return;
    }
    if !run.signals.is_empty() {
        return;
    }
    // The same wavelength in every run of a sequence, or they could not share a calibration.
    let nm = if s.start_nm <= 254.0 && s.nm(s.wavelengths - 1) >= 254.0 { 254.0 } else { s.nm(strongest(s, &s.values, columns(s, None))) };
    if let Ok(signal) = band(&Cow::Borrowed(s), Band { nm, width: 4.0, auto: true }) {
        run.notes.push(format!("{ALONE} The trace shown is their mean from {} to {} nm. Another wavelength can be chosen under Spectra.", tidy(nm - 2.0), tidy(nm + 2.0)));
        run.signals.push(signal);
    }
}

/// Many columns named after evenly spaced wavelengths are spectra, as ChemStation exports them.
fn gather(run: &mut Run) {
    // Curves of a purification may be named after their wavelength too, but spectra count in minutes.
    if run.signals.iter().any(|s| s.axis.is_some()) {
        return;
    }
    let names: Option<Vec<f64>> = run.signals.iter().map(|s| s.name.trim().trim_end_matches("nm").trim().parse::<f64>().ok().filter(|v| (100.0..=1200.0).contains(v))).collect();
    let Some(nm) = names.filter(|n| n.len() >= 20) else { return };
    let (first, step) = (&run.signals[0], (nm[nm.len() - 1] - nm[0]) / (nm.len() - 1) as f64);
    let alike = run.signals.iter().all(|s| s.values.len() == first.values.len() && s.start_min == first.start_min && s.step_min == first.step_min && s.gaps.is_empty());
    if !(step > 0.0) || !alike || nm.iter().enumerate().any(|(i, v)| (v - nm[0] - step * i as f64).abs() > 0.1 * step) {
        return;
    }
    let values = (0..first.values.len()).flat_map(|i| run.signals.iter().map(move |s| s.values[i] as f32)).collect();
    run.spectra = Some(Spectra { units: first.units.clone(), start_min: first.start_min, step_min: first.step_min, times: first.values.len(), start_nm: nm[0], step_nm: step, wavelengths: nm.len(), values, ..Spectra::default() });
    run.signals.clear();
}

/// Adds what another file of the same injection holds. A trace that only stood in for a missing one
/// goes when a recorded one arrives.
pub fn join(run: &mut Run, part: &mut Run) {
    let stand_in = |r: &Run| r.signals.iter().all(|s| s.band.is_some());
    let drop = |r: &mut Run| {
        r.signals.clear();
        r.notes.retain(|n| !n.starts_with(ALONE));
    };
    if !stand_in(part) && stand_in(run) {
        drop(run);
    } else if stand_in(part) {
        drop(part);
    }
    if run.spectra.is_none() {
        run.spectra = part.spectra.take();
    }
}

// Shared pieces ---------------------------------------------------------

/// A number without needless decimals.
fn tidy(v: f64) -> String {
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').into()
}

/// Six digits that count. The detector gives no more.
fn round(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return 0.0;
    }
    let k = 10f64.powi(5 - v.abs().log10().floor() as i32);
    if k.is_finite() && k > 0.0 { (v * k).round() / k } else { v }
}
fn rounded(v: impl IntoIterator<Item = f32>) -> Vec<f64> {
    v.into_iter().map(|x| round(x as f64)).collect()
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// The spectra, less those of a blank run at the same moments when there is one.
fn take_away<'a>(s: &'a Spectra, blank: Option<&Run>) -> Result<Cow<'a, Spectra>, String> {
    let Some(run) = blank else { return Ok(Cow::Borrowed(s)) };
    let b = run.spectra.as_ref().ok_or_else(|| format!("{} holds no spectra, so it cannot serve as the blank", run.file))?;
    // Every wavelength needs its own partner in the blank.
    let shift = b.column(s.start_nm).round();
    if shift < 0.0 || shift as usize + s.wavelengths > b.wavelengths || (0..s.wavelengths).any(|j| (s.nm(j) - b.nm(j + shift as usize)).abs() > 0.01 * b.step_nm) {
        return Err(format!("{} was recorded at other wavelengths, so it cannot serve as the blank", run.file));
    }
    let (shift, mut out) = (shift as usize, s.clone());
    let mut k = 0;
    for i in 0..s.times {
        let t = s.time(i);
        while k + 2 < b.times && b.time(k + 1) < t {
            k += 1;
        }
        let f = ((t - b.time(k)) / (b.time(k + 1) - b.time(k))).clamp(0.0, 1.0) as f32;
        let (p, q) = (b.row(k), b.row(k + 1));
        for (j, v) in out.values[i * s.wavelengths..(i + 1) * s.wavelengths].iter_mut().enumerate() {
            *v -= p[j + shift] + (q[j + shift] - p[j + shift]) * f;
        }
    }
    Ok(Cow::Owned(out))
}

/// The columns a peak is judged by, first and last.
fn columns(s: &Spectra, asked: Option<[f64; 2]>) -> [usize; 2] {
    let ends = |[a, b]: [f64; 2]| [(s.column(a) - 1e-6).ceil().max(0.0) as usize, ((s.column(b) + 1e-6).floor().max(0.0) as usize).min(s.wavelengths - 1)];
    let all = [0, s.wavelengths - 1];
    let usable = |c: [usize; 2]| c[1] >= c[0] + 9;
    if let Some(c) = asked.map(ends) {
        return if usable(c) { c } else { all };
    }
    let mut c = ends(JUDGED);
    if !usable(c) {
        return all;
    }
    // Coloured substances absorb further up. The range follows them as far as they reach.
    let swing: Vec<f32> = (c[0]..s.wavelengths).map(|j| {
        let (lo, hi) = (0..s.times).map(|i| s.row(i)[j]).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        hi - lo
    }).collect();
    let most = swing.iter().cloned().fold(0.0, f32::max);
    if let Some(k) = swing.iter().rposition(|v| *v > 0.1 * most) {
        c[1] = c[1].max(c[0] + k);
    }
    c
}

fn strongest(s: &Spectra, values: &[f32], [a, b]: [usize; 2]) -> usize {
    let best = values.chunks_exact(s.wavelengths).flat_map(|r| r[a..=b].iter().enumerate()).max_by(|x, y| x.1.total_cmp(y.1));
    a + best.map_or(0, |x| x.0)
}

// One wavelength --------------------------------------------------------

/// The mean over a stretch of wavelengths, as an ordinary trace on evenly spaced times.
fn band(s: &Spectra, b: Band) -> Result<Signal, String> {
    let (low, high) = (s.start_nm, s.nm(s.wavelengths - 1));
    if !b.nm.is_finite() || !(0.0..=1000.0).contains(&b.width) || b.nm < low - 1e-6 || b.nm > high + 1e-6 {
        return Err(format!("the spectra run from {} to {} nm, so there is no trace at {} nm", tidy(low), tidy(high), tidy(b.nm)));
    }
    let mut inside: Vec<usize> = (0..s.wavelengths).filter(|j| (s.nm(*j) - b.nm).abs() <= b.width / 2.0 + 1e-6).collect();
    if inside.is_empty() {
        inside.push(s.column_at(b.nm));
    }
    let (from, to) = (inside[0], inside[inside.len() - 1]);
    let values: Vec<f64> = (0..s.times).map(|i| s.row(i)[from..=to].iter().map(|v| *v as f64).sum::<f64>() / inside.len() as f64).collect();
    let mut signal = if s.at.is_empty() {
        Signal { start_min: s.start_min, step_min: s.step_min, values, ..Signal::default() }
    } else {
        io::trace(&s.at, &values.iter().map(|v| Some(*v)).collect::<Vec<_>>(), 1.0).map_err(|e| e.to_string())?
    };
    (signal.name, signal.units, signal.band) = (format!("{} nm, {} nm wide", tidy(b.nm), tidy(b.width)), s.units.clone(), Some(b));
    Ok(signal)
}

/// Gives a run exactly these traces out of its spectra, after the ones it was read with.
fn set_bands(engine: &mut Engine, p: &Value) -> Result<Value, String> {
    let bands: Vec<Band> = read(&p["bands"])?;
    let run = engine.run(&p["run"])?;
    if bands.len() > 200 {
        return Err("that is more wavelengths than a run can hold".into());
    }
    let mut fresh: Vec<Signal> = vec![];
    for b in bands {
        let s = run.spectra.as_ref().ok_or_else(|| format!("{} holds no spectra", run.file))?;
        fresh.push(band(s, Band { auto: false, ..b })?);
    }
    let run = engine.run_mut(&p["run"])?;
    run.signals.retain(|s| s.band.is_none_or(|b| b.auto));
    let (id, first) = (run.id, run.signals.len());
    run.signals.extend(fresh.iter().cloned());
    engine.forget(id, first);
    Ok(json!({ "first": first, "signals": fresh }))
}

/// What the spectra cover, and their highest point.
fn highest(s: &Spectra, blank: Option<&Run>, _: &Value) -> Result<Value, String> {
    let s = take_away(s, blank)?;
    let at = s.values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |x| x.0);
    let (i, j) = (at / s.wavelengths, at % s.wavelengths);
    Ok(json!({ "spectra": s.times, "wavelengths": s.wavelengths, "from_min": round(s.time(0)), "to_min": round(s.time(s.times - 1)), "from_nm": s.start_nm, "to_nm": s.nm(s.wavelengths - 1), "units": s.units, "highest": round(s.values[at] as f64), "highest_at_min": round(s.time(i)), "highest_nm": s.nm(j) }))
}

// The picture -----------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    width: usize,
    height: usize,
    from_min: Option<f64>,
    to_min: Option<f64>,
    from_nm: Option<f64>,
    to_nm: Option<f64>,
    /// Measures every wavelength from its own usual level, so that solvent does not colour it all.
    #[serde(default)]
    level: bool,
}

/// Where each cell of a side takes its values from: the samples that fall into it, or a place between
/// two when none does.
fn cells(n: usize, from: f64, to: f64, count: usize, place: impl Fn(f64) -> f64) -> Vec<(usize, usize, f32)> {
    let last = (n - 1) as f64;
    (0..count).map(|k| {
        let edge = |k: f64| place(from + (to - from) * k / count as f64);
        let (a, b, mid) = (edge(k as f64).clamp(-0.5, last + 0.5), edge(k as f64 + 1.0).clamp(-0.5, last + 0.5), edge(k as f64 + 0.5).clamp(0.0, last));
        let (i, j) = (a.ceil().max(0.0), (b.ceil() - 1.0).min(last));
        if j >= i { (i as usize, j as usize, -1.0) } else { ((mid.floor()).min(last - 1.0) as usize, mid.floor() as usize + 1, mid.fract() as f32) }
    }).map(|(i, j, f)| if f < 0.0 { (i, j, f) } else { (i, (i + 1).min(n - 1), if j > n - 1 { 1.0 } else { f }) }).collect()
}

/// The whole run in as many cells as there is room for. A cell keeps the highest point in it, so
/// no peak can vanish.
fn picture(s: &Spectra, blank: Option<&Run>, p: &Value) -> Result<Value, String> {
    let f: Frame = read(p)?;
    if !(1..=4096).contains(&f.width) || !(1..=4096).contains(&f.height) {
        return Err("a picture is 1 to 4096 cells wide and high".into());
    }
    let s = take_away(s, blank)?;
    let (end, top) = (s.time(s.times - 1), s.nm(s.wavelengths - 1));
    let (x0, x1, y0, y1) = (f.from_min.unwrap_or(s.start_min), f.to_min.unwrap_or(end), f.from_nm.unwrap_or(s.start_nm), f.to_nm.unwrap_or(top));
    if !(x1 > x0 && y1 > y0) || [x0, x1, y0, y1].iter().any(|v| !v.is_finite()) {
        return Err("the picture ends before it starts".into());
    }
    let row = |t: f64| {
        if s.at.is_empty() {
            return (t - s.start_min) / s.step_min;
        }
        let i = s.at.partition_point(|x| *x <= t).clamp(1, s.times - 1);
        (i - 1) as f64 + (t - s.at[i - 1]) / (s.at[i] - s.at[i - 1])
    };
    let (across, up) = (cells(s.times, x0, x1, f.width, row), cells(s.wavelengths, y0, y1, f.height, |nm| s.column(nm)));
    let level: Vec<f32> = if f.level { (0..s.wavelengths).map(|j| usual(&s, j)).collect() } else { vec![0.0; s.wavelengths] };
    // First along the wavelengths of every row that is needed, then along the time.
    let (a, z) = (across.iter().map(|c| c.0).min().unwrap_or(0), across.iter().map(|c| c.1).max().unwrap_or(0));
    let mut thin = vec![0f32; (z - a + 1) * f.height];
    for (i, out) in (a..=z).zip(thin.chunks_exact_mut(f.height)) {
        let r = s.row(i);
        for (o, &(p, q, part)) in out.iter_mut().zip(&up) {
            *o = if part < 0.0 { (p..=q).map(|j| r[j] - level[j]).fold(f32::MIN, f32::max) } else { let (u, v) = (r[p] - level[p], r[q] - level[q]); u + (v - u) * part };
        }
    }
    let at = |i: usize, k: usize| thin[(i - a) * f.height + k];
    let mut out = Vec::with_capacity(f.width * f.height);
    for k in (0..f.height).rev() {
        for &(p, q, part) in &across {
            out.push(if part < 0.0 { (p..=q).map(|i| at(i, k)).fold(f32::MIN, f32::max) } else { at(p, k) + (at(q, k) - at(p, k)) * part });
        }
    }
    let (lo, hi) = out.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    let unit = if hi > lo { 65_535.0 / (hi as f64 - lo as f64) } else { 0.0 };
    let bytes: Vec<u8> = out.iter().flat_map(|v| (((*v as f64 - lo as f64) * unit).round() as u16).to_le_bytes()).collect();
    Ok(json!({ "width": f.width, "height": f.height, "from_min": x0, "to_min": x1, "from_nm": y0, "to_nm": y1, "lowest": lo, "highest": hi, "cells": letters(&bytes) }))
}

/// The level one wavelength spends most of the run at.
fn usual(s: &Spectra, j: usize) -> f32 {
    let every = s.times.div_ceil(1000);
    median((0..s.times).step_by(every).map(|i| s.row(i)[j] as f64).collect()).unwrap_or(0.0) as f32
}

/// Bytes as base64: rows from the longest wavelength down, two bytes a cell, the low one first.
fn letters(b: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).for_each(|i| out.push(if i <= c.len() { LETTERS[(v >> (18 - 6 * i)) as usize & 63] as char } else { '=' }));
    }
    out
}

// One spectrum ----------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Moment {
    at_min: f64,
    /// Two times. The straight line between their spectra is taken away.
    #[serde(default)]
    between: Option<[f64; 2]>,
}

fn spectrum(s: &Spectra, blank: Option<&Run>, p: &Value) -> Result<Value, String> {
    let m: Moment = read(p)?;
    if !m.at_min.is_finite() || m.between.is_some_and(|b| !(b[1] > b[0])) {
        return Err("a spectrum needs a time, and a background two times in order".into());
    }
    let i = s.row_at(m.at_min);
    let from = blank.map(|r| r.file.clone());
    // Only the rows that matter, so that a pointer can move over the picture and be followed.
    let rows: Vec<usize> = [Some(i), m.between.map(|b| s.row_at(b[0])), m.between.map(|b| s.row_at(b[1]))].into_iter().flatten().collect();
    let part = Spectra { times: rows.len(), at: rows.iter().map(|r| s.time(*r)).collect(), values: rows.iter().flat_map(|r| s.row(*r)).copied().collect(), units: s.units.clone(), nms: s.nms.clone(), ..*s };
    let mut some = part.clone();
    if blank.is_some() {
        // The blank is followed forwards in time, one moment after the other.
        for (k, t) in part.at.iter().enumerate() {
            let one = Spectra { times: 1, at: vec![*t], values: part.row(k).to_vec(), units: String::new(), nms: s.nms.clone(), ..part };
            some.values[k * s.wavelengths..(k + 1) * s.wavelengths].copy_from_slice(&take_away(&one, blank)?.values);
        }
    }
    let mut v = some.row(0).to_vec();
    let mut away = from.map(|f| format!("the blank run {f} at the same moment"));
    if rows.len() == 3 && some.at[2] > some.at[1] {
        let f = ((some.at[0] - some.at[1]) / (some.at[2] - some.at[1])) as f32;
        v.iter_mut().enumerate().for_each(|(j, v)| *v -= some.row(1)[j] + (some.row(2)[j] - some.row(1)[j]) * f);
        let line = format!("a straight line from the spectrum at {:.3} min to the one at {:.3} min", some.at[1], some.at[2]);
        away = Some(away.map_or(line.clone(), |a| format!("{a}, then {line}")));
    }
    let best = v.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |x| x.0);
    let tops = tops(s, &v);
    Ok(json!({ "at_min": some.at[0], "tops_nm": tops, "units": s.units, "start_nm": s.start_nm, "step_nm": s.step_nm, "nms": (!s.nms.is_empty()).then_some(&s.nms), "highest": round(v[best] as f64), "highest_nm": s.nm(best), "taken_away": away, "values": rounded(v) }))
}

/// The wavelengths a spectrum has its tops at, leaving out ripples.
fn tops(s: &Spectra, v: &[f32]) -> Vec<f64> {
    let y: Vec<f64> = v.iter().map(|x| *x as f64).collect();
    let (left, mut right) = (lowest_before(y.iter()), lowest_before(y.iter().rev()));
    right.reverse();
    let (lo, hi) = y.iter().fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
    (1..y.len().saturating_sub(1)).filter(|&j| y[j] > y[j - 1] && y[j] >= y[j + 1] && y[j] - left[j].max(right[j]) > 0.03 * (hi - lo)).map(|j| s.nm(j)).collect()
}

// Evenness --------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    /// Peaks as they were measured. Without them only those found in the spectra are judged.
    #[serde(default)]
    peaks: Vec<Span>,
    #[serde(default)]
    from_nm: Option<f64>,
    #[serde(default)]
    to_nm: Option<f64>,
    /// Leaves out the numbers for drawing.
    #[serde(default)]
    short: bool,
}

#[derive(Clone, Copy, Deserialize)]
struct Span {
    start_min: f64,
    retention_min: f64,
    end_min: f64,
}

/// A peak as rows: first, top, last, and the ends of the baseline it shares with its neighbours.
#[derive(Clone, Copy, Debug)]
struct Hill {
    a: usize,
    top: usize,
    b: usize,
    base: [usize; 2],
    /// Which of the peaks asked about, or none for one found in the spectra alone.
    asked: Option<usize>,
}

/// The angle between two spectra in degrees. 0 is the same shape whatever the size, 90 has nothing
/// in common.
pub fn angle(a: &[f32], b: &[f32]) -> Option<f64> {
    let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| *p as f64 * *q as f64).sum::<f64>();
    let size = (dot(a, a) * dot(b, b)).sqrt();
    (size > 0.0 && size.is_finite()).then(|| libm::acos((dot(a, b) / size).clamp(-1.0, 1.0)).to_degrees())
}

/// The part of the spectra a verdict rests on.
struct View<'a> {
    s: &'a Spectra,
    /// First and last column.
    c: [usize; 2],
}

impl View<'_> {
    fn row(&self, i: usize) -> &[f32] {
        &self.s.row(i)[self.c[0]..=self.c[1]]
    }
    /// One spectrum above the straight line between two others.
    fn above(&self, i: usize, [a, b]: [usize; 2], out: &mut Vec<f32>) {
        let f = if b > a { ((self.s.time(i) - self.s.time(a)) / (self.s.time(b) - self.s.time(a))) as f32 } else { 0.0 };
        out.clear();
        out.extend(self.row(i).iter().zip(self.row(a).iter().zip(self.row(b))).map(|(v, (p, q))| v - (p + (q - p) * f)));
    }
    /// The highest point of every spectrum.
    fn ridge(&self) -> Vec<f64> {
        (0..self.s.times).map(|i| self.row(i).iter().cloned().fold(f32::MIN, f32::max) as f64).collect()
    }
    /// How much spectra differ where nothing comes out: the middle of quiet stretches as wide as a
    /// peak, above the same straight line a peak gets. In signal units per wavelength.
    fn noise(&self, hills: &[Hill]) -> Option<f64> {
        let n = self.s.times;
        let half = median(hills.iter().map(|h| ((h.b - h.a) / 2) as f64).collect()).map_or(8, |w| (w as usize).clamp(4, 100));
        // How many busy rows come before each one.
        let mut edge = vec![0i32; n + 1];
        for h in hills {
            edge[h.a.saturating_sub(half / 2)] += 1;
            edge[(h.b + half / 2 + 1).min(n)] -= 1;
        }
        let (mut now, mut sum, mut busy) = (0, 0usize, vec![0usize; n + 1]);
        for i in 0..n {
            now += edge[i];
            sum += (now > 0) as usize;
            busy[i + 1] = sum;
        }
        let (mut found, mut d) = (vec![], vec![]);
        for c in (half..n.saturating_sub(half)).step_by((half / 3).max(1)) {
            if busy[c + half + 1] > busy[c - half] {
                continue;
            }
            let (from, to) = (c - half / 2, c + half / 2);
            let every = ((to - from) / 12).max(1);
            let one: Vec<f64> = (from..=to).step_by(every).map(|i| {
                self.above(i, [c - half, c + half], &mut d);
                let mean = d.iter().map(|v| *v as f64).sum::<f64>() / d.len() as f64;
                (d.iter().map(|v| (*v as f64 - mean).powi(2)).sum::<f64>() / d.len() as f64).sqrt()
            }).collect();
            found.push(one.iter().sum::<f64>() / one.len() as f64);
        }
        if found.len() < 3 { None } else { median(found).filter(|v| *v > 0.0) }
    }

    /// The peaks that stand out at any wavelength.
    fn hills(&self) -> Vec<Hill> {
        let y = self.ridge();
        // The first look takes the point to point noise. The second one knows where it is quiet.
        let rough = median(y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).collect()).unwrap_or(0.0) / 1.65;
        let most = y.iter().cloned().fold(f64::MIN, f64::max) - y.iter().cloned().fold(f64::MAX, f64::min);
        let mut noise = rough.max(most * 1e-6);
        let mut hills = vec![];
        for _ in 0..3 {
            let width = median(hills.iter().map(|h: &Hill| (h.b - h.a) as f64).collect()).map_or(self.s.times / 20, |w| 2 * w as usize).max(10);
            hills = self.pick(&less_course(&y, width), noise);
            match self.noise(&hills) {
                Some(n) if (n / noise - 1.0).abs() > 0.02 => noise = n,
                _ => break,
            }
        }
        hills
    }

    /// Tops that rise clear of both sides, and how far each reaches: down to 2% of its height, or to
    /// the valley before the next one.
    fn pick(&self, y: &[f64], noise: f64) -> Vec<Hill> {
        let (n, clear, wobble) = (y.len(), CLEAR * noise, 2.3 * noise);
        let (left, right) = (lowest_before(y.iter()), { let mut r = lowest_before(y.iter().rev()); r.reverse(); r });
        let mut out: Vec<Hill> = vec![];
        for i in 1..n.saturating_sub(1) {
            if !(y[i] > y[i - 1] && y[i] >= y[i + 1]) || y[i] - left[i].max(right[i]) < clear {
                continue;
            }
            let (mut a, mut b) = (i, i);
            while a > 0 && y[a - 1] < y[a] + wobble && y[a] > 0.02 * y[i] {
                a -= 1;
            }
            while b + 1 < n && y[b + 1] < y[b] + wobble && y[b] > 0.02 * y[i] {
                b += 1;
            }
            out.push(Hill { a, top: i, b, base: [a, b], asked: None });
        }
        // Two that never come down between them share one baseline, from before the first to after the last.
        let apart = |p: &Hill, q: &Hill| q.a > p.b + 1 || y[q.a] < 0.05 * y[p.top].min(y[q.top]);
        share(&mut out, apart);
        out
    }

    fn judge(&self, h: &Hill, noise: Option<f64>) -> Judged {
        let n = (self.c[1] - self.c[0] + 1) as f64;
        let size = |v: &[f32]| v.iter().map(|x| *x as f64 * *x as f64).sum::<f64>().sqrt();
        let swing = |v: &[f32]| { let (l, u) = v.iter().fold((f32::MAX, f32::MIN), |(l, u), x| (l.min(*x), u.max(*x))); (u - l) as f64 };
        let (mut d, mut top) = (vec![], vec![]);
        self.above(h.top, h.base, &mut top);
        let (whole, full) = (size(&top), swing(&top));
        let middle = |v: &[f32]| { let (mut a, mut b) = (0.0, 0.0); for (j, x) in v.iter().enumerate().filter(|x| *x.1 > 0.0) { a += *x as f64 * self.s.nm(self.c[0] + j); b += *x as f64; } if b > 0.0 { Some(a / b) } else { None } };
        let centre = middle(&top).unwrap_or(self.s.nm(self.c[0]));
        let floor = noise.unwrap_or(0.0) * n.sqrt();
        let (mut foreign, mut all, mut count, mut centres) = (0.0, 0.0, 0usize, vec![]);
        let (mut first, mut last, mut worst) = (h.top, h.top, (0.0, h.top));
        for i in h.a..=h.b {
            self.above(i, h.base, &mut d);
            let (now, high) = (size(&d), swing(&d));
            // Where little is left of the peak, its middle wavelength is mostly noise and is drawn back.
            let trust = now * now / (now * now + 100.0 * floor * floor);
            if high >= 0.25 * full {
                (first, last) = (first.min(i), last.max(i));
            }
            centres.push([round(self.s.time(i)), round(centre + (middle(&d).unwrap_or(centre) - centre) * if trust.is_finite() { trust } else { 0.0 })]);
            if !(high >= 0.1 * full) || !(whole > 0.0) {
                continue;
            }
            let along = d.iter().zip(&top).map(|(p, q)| *p as f64 * *q as f64).sum::<f64>() / whole;
            let rest = d.iter().zip(&top).map(|(p, q)| (*p as f64 - along * *q as f64 / whole).powi(2)).sum::<f64>().sqrt();
            if rest > worst.0 {
                worst = (rest, i);
            }
            (foreign, all, count) = (foreign + rest, all + now, count + 1);
        }
        let share = |v: f64| if all > 0.0 { 100.0 * v / all } else { 100.0 };
        let (foreign, still) = (share(foreign), noise.map(|_| share(floor * count as f64)));
        let times = still.map(|s| foreign / s).filter(|r| r.is_finite());
        let touches = h.base != [h.a, h.b];
        // What is too much or too little at the worst moment, seen along the wavelengths.
        self.above(worst.1, h.base, &mut d);
        let along = d.iter().zip(&top).map(|(p, q)| *p as f64 * *q as f64).sum::<f64>() / whole.max(f64::MIN_POSITIVE);
        let off = d.iter().zip(&top).map(|(p, q)| (*p as f64 - along * *q as f64 / whole.max(f64::MIN_POSITIVE)).abs()).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |x| x.0);
        let (worst_min, worst_nm) = (self.s.time(worst.1), self.s.nm(self.c[0] + off));
        let pc = |v: f64| if v < 1.0 { format!("{v:.2}%") } else if v < 10.0 { format!("{v:.1}%") } else { format!("{v:.0}%") };
        let (word, mut why) = match (still, times) {
            (None, _) | (_, None) => ("Too small to say", "This run has no quiet stretch, so there is no noise to compare with.".to_string()),
            _ if count < 5 => ("Too small to say", format!("Only {count} spectra were taken across it. Five are needed.")),
            (Some(s), _) if s > 50.0 => ("Too small to say", "It hardly rises out of the noise in the spectra.".into()),
            (Some(s), _) if s > LOST => ("Too small to say", format!("Noise alone would give a mismatch of {}, which hides anything else.", pc(s))),
            (Some(s), Some(r)) => {
                let begin = format!("{} of the signal does not match the spectrum at the top. Noise alone would give about {}.", pc(foreign), pc(s));
                if r <= LIMITS[0] {
                    ("Even", format!("The spectrum keeps its shape from front to tail. {begin} A mismatch below {} would not have been noticed.", pc(LIMITS[0] * s)))
                } else {
                    let r = if r < 10.0 { format!("{r:.1}") } else { format!("{r:.0}") };
                    (if times.unwrap_or(0.0) > LIMITS[1] { "Mixed" } else { "Uneven" }, format!("{begin} That is {r} times the noise. It differs most at {worst_min:.3} min, around {worst_nm:.0} nm."))
                }
            }
        };
        let found = matches!(word, "Uneven" | "Mixed");
        if word == "Mixed" {
            why.push_str(" More than one substance seems to come out here, so do not report the area as one.");
        }
        if touches && found {
            why.push_str(" It touches its neighbour, which reaches into it.");
        }
        if found && foreign < 1.0 {
            why.push_str(" That is little. On a peak this tall, small faults of the detector show up as well.");
        }
        let high = self.row(h.top).iter().cloned().fold(f32::MIN, f32::max) as f64;
        if self.s.units.eq_ignore_ascii_case("mAU") && high > 1500.0 || self.s.units.eq_ignore_ascii_case("AU") && high > 1.5 {
            why.push_str(&format!(" The detector reads {high:.0} {} here. Many no longer read true that high, which bends the spectrum by itself.", self.s.units));
        }
        let best = strongest(self.s, &self.s_row_above(h.top, h.base), self.c);
        let spectra: Vec<(Vec<f32>, usize)> = [first, h.top, last].into_iter().map(|i| (self.s_row_above(i, h.base), i)).collect();
        let judged = |v: &(Vec<f32>, usize)| angle(&v.0[self.c[0]..=self.c[1]], &top).map(round);
        let mut out = json!({
            "peak": h.asked, "at_min": round(self.s.time(h.top)), "start_min": round(self.s.time(h.a)), "end_min": round(self.s.time(h.b)), "word": word, "why": why,
            "mismatch_percent": round(foreign), "noise_percent": still.map(round), "times_noise": times.map(round), "spectra": count,
            "highest": round(spectra[1].0[best] as f64), "highest_nm": self.s.nm(best), "tops_nm": tops(self.s, &spectra[1].0), "differs_at_min": found.then(|| round(worst_min)), "differs_nm": found.then_some(worst_nm),
            "front_degrees": judged(&spectra[0]), "tail_degrees": judged(&spectra[2]), "background_min": [round(self.s.time(h.base[0])), round(self.s.time(h.base[1]))], "touches": touches,
        });
        let drawing = json!({ "centres": centres, "front": { "at_min": self.s.time(first), "values": rounded(spectra[0].0.iter().copied()) }, "top": { "at_min": self.s.time(h.top), "values": rounded(spectra[1].0.iter().copied()) }, "tail": { "at_min": self.s.time(last), "values": rounded(spectra[2].0.iter().copied()) } });
        Judged { h: *h, brief: out.take(), drawing }
    }

    /// A whole spectrum above the line, also outside the judged wavelengths.
    fn s_row_above(&self, i: usize, base: [usize; 2]) -> Vec<f32> {
        let mut out = vec![];
        View { s: self.s, c: [0, self.s.wavelengths - 1] }.above(i, base, &mut out);
        out
    }
}

struct Judged {
    h: Hill,
    brief: Value,
    drawing: Value,
}

/// The lowest point between each place and the last higher one before it.
fn lowest_before<'a>(y: impl Iterator<Item = &'a f64>) -> Vec<f64> {
    let mut higher: Vec<(f64, f64)> = vec![];
    y.map(|&v| {
        let mut low = v;
        while let Some(&(h, l)) = higher.last().filter(|x| x.0 <= v) {
            debug_assert!(h <= v);
            low = low.min(l);
            higher.pop();
        }
        higher.push((v, low));
        low
    }).collect()
}

/// A trace without its slow course: what is left above the highest line that a flat ruler `width`
/// rows long can reach from below.
fn less_course(y: &[f64], width: usize) -> Vec<f64> {
    fn slide(y: &[f64], half: usize, better: fn(&f64, &f64) -> bool) -> Vec<f64> {
        let mut best: std::collections::VecDeque<usize> = Default::default();
        let mut out = Vec::with_capacity(y.len());
        for i in 0..y.len() + half {
            if i < y.len() {
                while best.back().is_some_and(|k| better(&y[i], &y[*k])) {
                    best.pop_back();
                }
                best.push_back(i);
            }
            if i >= half {
                while best.front().is_some_and(|k| *k + half < i - half) {
                    best.pop_front();
                }
                out.push(y[best[0]]);
            }
        }
        out
    }
    let half = width.min(y.len());
    let course = slide(&slide(y, half, |a, b| a <= b), half, |a, b| a >= b);
    y.iter().zip(course).map(|(v, c)| v - c).collect()
}

/// Gives every peak in a row of touching ones the same two baseline ends.
fn share(hills: &mut [Hill], apart: impl Fn(&Hill, &Hill) -> bool) {
    let mut from = 0;
    for k in 1..=hills.len() {
        if k < hills.len() && !apart(&hills[k - 1], &hills[k]) {
            continue;
        }
        let base = [hills[from].a, hills[from..k].iter().map(|h| h.b).max().unwrap_or(0)];
        hills[from..k].iter_mut().for_each(|h| h.base = base);
        from = k;
    }
}

fn evenness(s: &Spectra, blank: Option<&Run>, p: &Value) -> Result<Value, String> {
    let q: Question = read(p)?;
    let s = take_away(s, blank)?;
    let asked = if q.from_nm.is_some() || q.to_nm.is_some() { Some([q.from_nm.unwrap_or(JUDGED[0]), q.to_nm.unwrap_or(JUDGED[1])]) } else { None };
    let v = View { c: columns(&s, asked), s: &s };
    let seen = v.hills();
    let mut hills: Vec<Hill> = vec![];
    for (k, p) in q.peaks.iter().enumerate() {
        if ![p.start_min, p.retention_min, p.end_min].iter().all(|t| t.is_finite()) || p.end_min < p.start_min {
            return Err(format!("peak {} ends before it starts", k + 1));
        }
        let (a, b) = (s.row_at(p.start_min), s.row_at(p.end_min));
        hills.push(Hill { a, top: s.row_at(p.retention_min).clamp(a, b), b, base: [a, b], asked: Some(k) });
    }
    hills.sort_by_key(|h| (h.a, h.top));
    // Two that only meet where the trace is back at the bottom each keep their own baseline.
    let ridge = v.ridge();
    share(&mut hills, |p, q| {
        let above = |i: usize| ridge[i] - ridge[p.a] - (ridge[q.b] - ridge[p.a]) * (i - p.a) as f64 / (q.b - p.a).max(1) as f64;
        q.a > p.b || above(q.a) < 0.05 * above(p.top).min(above(q.top))
    });
    let extra: Vec<Hill> = seen.iter().filter(|h| !hills.iter().any(|m| (m.a..=m.b).contains(&h.top))).copied().collect();
    let everything: Vec<Hill> = hills.iter().chain(&seen).copied().collect();
    let noise = v.noise(&everything);
    let mut rows: Vec<Judged> = hills.iter().chain(&extra).map(|h| v.judge(h, noise)).collect();
    rows.sort_by_key(|r| r.h.top);
    let peaks: Vec<Value> = rows.into_iter().map(|mut r| {
        if let (false, Some(to), Value::Object(from)) = (q.short, r.brief.as_object_mut(), r.drawing) {
            to.extend(from);
        }
        r.brief
    }).collect();
    let taken = blank.map_or("a straight line under each peak".into(), |r| format!("the blank run {}, then a straight line under each peak", r.file));
    let doubt = blank.is_none() && peaks.iter().any(|p| p["word"] == "Mixed" || p["word"] == "Uneven");
    let advice = doubt.then_some("No blank run was taken away. A solvent that changes during the run can make a peak look Uneven or Mixed by itself. Take away a run of the solvent alone before you rely on those words.");
    Ok(json!({ "peaks": peaks, "advice": advice, "noise": noise.map(round), "units": s.units, "judged_nm": [s.nm(v.c[0]), s.nm(v.c[1])], "taken_away": taken, "cannot_see": BLIND }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_angle_between_spectra() {
        // 90 degrees less twice the angle whose tangent is 3/4.
        assert!((angle(&[3.0, 4.0], &[4.0, 3.0]).unwrap() - 16.2602).abs() < 5e-5);
        assert_eq!(angle(&[1.0, 0.0], &[0.0, 5.0]), Some(90.0));
        assert_eq!(angle(&[0.0, 0.0], &[1.0, 1.0]), None);
    }

    #[test]
    fn the_lowest_point_before_a_higher_one() {
        assert_eq!(lowest_before([5.0, 1.0, 3.0, 2.0, 4.0, 6.0].iter()), [5.0, 1.0, 1.0, 2.0, 1.0, 1.0]);
    }

    #[test]
    fn a_slow_course_goes_and_a_peak_stays() {
        let y: Vec<f64> = (0..200).map(|i| i as f64 * 0.01 + if (95..105).contains(&i) { 7.0 } else { 0.0 }).collect();
        let d = less_course(&y, 20);
        assert!((d[100] - 7.0).abs() < 0.3 && d[50].abs() < 0.3 && d[199].abs() < 0.3, "{} {} {}", d[100], d[50], d[199]);
    }
}
