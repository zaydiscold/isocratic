//! Two runs against each other, peak by peak: what is new, what is gone, and how much more or less
//! there is of the rest.
//!
//! The areas are the ones every other page shows. The second run is moved, and stretched evenly, so
//! that the peaks both share lie on each other. It is never bent. A peak that has no partner is only
//! called new or gone where the other trace leaves no room for it: a peak lost in noise, or under a
//! larger neighbour, is said to be uncertain.
use crate::{engine::{side_by_side, Batch, Compound, Engine}, integrate::{noise, Peak}, model::Signal, sums::{comparable, in_units_of}, together::{match_peaks, middle, sample, Move}};
use serde_json::{json, Value};

/// How far the second run may be moved, as a part of the time compared, and how much it may be stretched.
const REACH: f64 = 0.10;
const STRETCH: f64 = 0.08;
/// Below this likeness of the two patterns nothing is moved.
const ALIKE: f64 = 0.45;
/// Above it a few shared peaks are enough.
const SURE: f64 = 0.70;
/// So many times what noise adds to an area is no accident any more.
const CLEAR: f64 = 4.0;
/// A height below this many times the noise could be missed in the other run.
const SEEN: f64 = 6.0;
/// Changes smaller than this are not remarked on unless asked, in percent.
const OVER: f64 = 5.0;
/// Peaks per run that take part in the search for the move, and points in the picture.
const TALL: usize = 60;
const POINTS: usize = 6000;
/// More peaks than this in one run are noise, or a file that is no chromatogram.
const MOST: usize = 5000;

/// Answers the operations of this part, or nothing when `op` is not one of them.
pub fn call(engine: &mut Engine, op: &str, params: &Value, _data: &[u8]) -> Option<Result<Value, String>> {
    match op {
        "two" => Some(compare(engine, params)),
        "two_demos" => Some(Ok(json!(DEMOS.iter().map(|d| json!({ "name": d.name, "about": d.about })).collect::<Vec<_>>()))),
        "two_demo" => Some(DEMOS.iter().find(|d| params["name"].as_str().is_none_or(|n| n.eq_ignore_ascii_case(d.name))).map(Demo::made).ok_or_else(|| "there is no such example".into())),
        _ => None,
    }
}

// Lining up -------------------------------------------------------------

/// Time and height of the tallest peaks, in the order of time.
fn tall(peaks: &[Peak], count: usize) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = peaks.iter().map(|p| (p.retention_min, p.height)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(count);
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// How alike two patterns of peaks are once the second is moved: 1 when every peak has a partner of
/// its size in its place. Roots of the heights count, so that one large peak does not decide alone.
fn alike(x: &[(f64, f64)], y: &[(f64, f64)], m: Move, tolerance: f64) -> (f64, Vec<(usize, usize)>) {
    let moved: Vec<(f64, f64)> = y.iter().map(|p| (m.go(p.0), p.1)).collect();
    let pairs = match_peaks(x, &moved, tolerance);
    let sum = |v: &[(f64, f64)]| v.iter().map(|p| p.1.sqrt()).sum::<f64>();
    let shared: f64 = pairs.iter().map(|(i, j)| libm::exp(-libm::pow((x[*i].0 - moved[*j].0) / tolerance, 2.0)) * libm::pow(x[*i].1 * y[*j].1, 0.25)).sum();
    let whole = (sum(x) * sum(y)).sqrt();
    (if whole > 0.0 { shared / whole } else { 0.0 }, pairs)
}

/// The straight line through the pairs, or a plain move where they do not ask for more.
fn through(pairs: &[(f64, f64)], span: f64, tolerance: f64) -> Move {
    let still = Move { at: middle(&mut pairs.iter().map(|(y, x)| x - y).collect::<Vec<_>>()), by: 1.0 };
    let (low, high) = pairs.iter().fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p.0), r.1.max(p.0)));
    if pairs.len() < 4 || high - low < 0.2 * span {
        return still;
    }
    let mut slopes = vec![];
    for (i, a) in pairs.iter().enumerate() {
        slopes.extend(pairs[i + 1..].iter().filter(|b| b.0 - a.0 > 0.1 * span).map(|b| (b.1 - a.1) / (b.0 - a.0)));
    }
    if slopes.is_empty() {
        return still;
    }
    let by = middle(&mut slopes);
    let bent = Move { at: middle(&mut pairs.iter().map(|(y, x)| x - by * y).collect::<Vec<_>>()), by };
    let left = |m: Move| pairs.iter().map(|(y, x)| (m.go(*y) - x).abs()).sum::<f64>() / pairs.len() as f64;
    if (by - 1.0).abs() <= STRETCH && left(bent) < 0.7 * left(still) && left(still) > 0.03 * tolerance { bent } else { still }
}

/// Where the second run belongs on the time of the first, how alike the two then are, through how many
/// peaks it was found, and another place where it fits as well, if there is one.
fn line_up(x: &[(f64, f64)], y: &[(f64, f64)], span: f64, tolerance: f64) -> (Move, f64, usize, Option<f64>) {
    if x.is_empty() || y.is_empty() {
        return (Move::NONE, 0.0, 0, None);
    }
    let reach = REACH * span + 1e-9;
    let mut tries = vec![Move::NONE];
    for a in x {
        tries.extend(y.iter().filter(|b| (a.0 - b.0).abs() <= reach).map(|b| Move { at: a.0 - b.0, by: 1.0 }));
    }
    // Two peaks far apart, laid on two others, give a move with a stretch.
    let few = |v: &[(f64, f64)]| { let mut v = v.to_vec(); v.sort_by(|a, b| b.1.total_cmp(&a.1)); v.truncate(9); v.sort_by(|a, b| a.0.total_cmp(&b.0)); v };
    let (fx, fy) = (few(x), few(y));
    for (i, a) in fx.iter().enumerate() {
        for b in fx[i + 1..].iter().filter(|b| b.0 - a.0 > 0.25 * span) {
            for (k, c) in fy.iter().enumerate().filter(|(_, c)| (c.0 - a.0).abs() <= reach) {
                for d in fy[k + 1..].iter().filter(|d| (d.0 - b.0).abs() <= reach) {
                    let by = (b.0 - a.0) / (d.0 - c.0);
                    if (by - 1.0).abs() <= STRETCH { tries.push(Move { at: a.0 - by * c.0, by }) }
                }
            }
        }
    }
    // A large move has to earn it: between two that fit alike, the smaller one stands.
    let mid = x.iter().map(|p| p.0).sum::<f64>() / x.len() as f64;
    let cost = |m: Move| 0.05 * (m.go(mid) - mid).abs() / reach + 0.05 * (m.by - 1.0).abs() / STRETCH;
    let scores = side_by_side(&tries, |m| alike(x, y, *m, tolerance).0 - cost(*m));
    let mut best = tries[scores.iter().enumerate().fold(0, |b, (i, s)| if *s > scores[b] + 1e-12 { i } else { b })];
    for _ in 0..4 {
        let (now, pairs) = alike(x, y, best, tolerance);
        let next = if pairs.is_empty() { best } else { through(&pairs.iter().map(|(i, j)| (y[*j].0, x[*i].0)).collect::<Vec<_>>(), span, tolerance) };
        if alike(x, y, next, tolerance).0 <= now + 1e-9 {
            break;
        }
        best = next;
    }
    let (score, pairs) = alike(x, y, best, tolerance);
    let rival = tries.iter().zip(&scores).filter(|(m, _)| (m.go(mid) - best.go(mid)).abs() > 2.0 * tolerance).max_by(|a, b| a.1.total_cmp(b.1)).map(|(m, s)| (m.back(mid) - mid, s + cost(*m))).filter(|r| r.1 > score - 0.03 && x.len().min(y.len()) > 1);
    // Two or three peaks out of many fall on each other by chance, wherever they are.
    if score < ALIKE || score < SURE && pairs.len() < 3.max(x.len().min(y.len()) / 3) {
        return (Move::NONE, score, 0, None);
    }
    (best, score, pairs.len(), rival.map(|r| r.0))
}

// Comparing -------------------------------------------------------------

struct Side {
    id: u32,
    name: String,
    signal: Signal,
    peaks: Vec<Peak>,
    noise: f64,
    /// The stretch in which peaks were looked for.
    seen: (f64, f64),
    /// What was said about a wave that was taken out of this run.
    waves: Vec<String>,
}

/// A flat top or a cut side: there is more of this peak than its area says.
fn cut(p: &Peak) -> bool {
    p.warnings.iter().any(|w| w.starts_with("Flat top") || w.starts_with("Cut off"))
}

impl Side {
    /// Whether the detector was read at this time, and a little to both sides of it.
    fn read(&self, t: f64, half: f64) -> bool {
        t - half >= self.seen.0 - self.signal.step_min && t + half <= self.seen.1 + self.signal.step_min && !self.signal.gaps.iter().any(|g| t + half > g[0] && t - half < g[1])
    }
    /// What noise and a baseline that is a little off can add to the area of a peak.
    fn doubt(&self, p: &Peak) -> f64 {
        let s = &self.signal;
        let points = ((p.end_min - p.start_min) / s.step_min).max(1.0);
        // Scatter of the sum of the points, and of the line drawn between the two ends.
        self.noise * s.step_min * s.area_factor() * (points + points * points / 12.0).sqrt()
    }
    /// How high the trace stands here above the baseline of the peak that covers it, if one does.
    fn room(&self, t: f64) -> Option<(usize, f64)> {
        let i = self.peaks.iter().position(|p| t > p.start_min && t < p.end_min)?;
        let (p, s) = (&self.peaks[i], &self.signal);
        let x = ((t - s.start_min) / s.step_min).clamp(0.0, s.values.len() as f64 - 1.0);
        let level = p.baseline[0] + (p.baseline[1] - p.baseline[0]) * (t - p.start_min) / (p.end_min - p.start_min).max(1e-12);
        Some((i, s.values[x.round() as usize] - level))
    }
}

/// How far a trace stands up here over what it does a width and a half to both sides.
fn bump(s: &Signal, t: f64, width: f64) -> Option<f64> {
    let mean = |from: f64, to: f64| {
        let at = |t: f64| ((t - s.start_min) / s.step_min).round();
        let (a, b) = (at(from), at(to));
        (a >= 0.0 && b < s.values.len() as f64 && b >= a).then(|| { let v = &s.values[a as usize..=b as usize]; v.iter().sum::<f64>() / v.len() as f64 })
    };
    Some(mean(t - 0.35 * width, t + 0.35 * width)? - (mean(t - 2.0 * width, t - 1.3 * width)? + mean(t + 1.3 * width, t + 2.0 * width)?) / 2.0)
}

fn percent(v: f64) -> String {
    let v = v.abs();
    if v >= 1000.0 { format!("{v:.0}%") } else if v >= 10.0 { format!("{v:.0}%") } else { format!("{v:.1}%") }
}

/// "a", "a and b", "a, b and c".
fn listed(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The ground under a trace: medians of short stretches outside the peaks, joined by straight lines.
/// A peak hides nothing of it, and a gradient that rises in a bow stays under the trace.
fn level(y: &[f64], peaks: &[(f64, f64)]) -> Vec<f64> {
    let mut free: Vec<bool> = y.iter().map(|v| v.is_finite()).collect();
    for (s, e) in peaks {
        let (s, e) = (s.floor().max(0.0) as usize, (e.ceil().max(0.0) as usize).min(y.len().saturating_sub(1)));
        (s..=e).for_each(|i| free[i] = false);
    }
    let block = (y.len() / 80).max(4);
    let anchors: Vec<(f64, f64)> = (0..y.len()).step_by(block).filter_map(|k| {
        let list: Vec<usize> = (k..(k + block).min(y.len())).filter(|i| free[*i]).collect();
        (!list.is_empty()).then(|| (list.iter().sum::<usize>() as f64 / list.len() as f64, middle(&mut list.iter().map(|i| y[*i]).collect::<Vec<_>>())))
    }).collect();
    let (Some(first), Some(last)) = (anchors.first(), anchors.last()) else {
        let low = y.iter().copied().filter(|v| v.is_finite()).fold(f64::MAX, f64::min);
        return vec![if low < f64::MAX { low } else { 0.0 }; y.len()];
    };
    let mut k = 0;
    (0..y.len()).map(|i| {
        let x = i as f64;
        if x <= first.0 { return first.1 }
        if x >= last.0 { return last.1 }
        while anchors[k + 1].0 < x { k += 1 }
        let (p, q) = (anchors[k], anchors[k + 1]);
        p.1 + (q.1 - p.1) * (x - p.0) / (q.0 - p.0)
    }).collect()
}

fn compare(engine: &Engine, params: &Value) -> Result<Value, String> {
    let known = ["method", "runs", "over_percent", "same_size", "line_up", "traces"];
    if let Some(k) = params.as_object().and_then(|o| o.keys().find(|k| !known.contains(&k.as_str()))) {
        return Err(format!("comparing two runs knows no \"{k}\""));
    }
    let batch: Batch = serde_json::from_value(json!({ "method": params.get("method").cloned().unwrap_or(json!({})), "runs": params["runs"] })).map_err(|e| e.to_string())?;
    if batch.runs.len() != 2 {
        return Err("this compares exactly two runs: the reference first, then the other".into());
    }
    let mut method = batch.method.clone();
    let compounds: Vec<Compound> = std::mem::take(&mut method.compounds);
    method.calibration = Default::default();
    (method.related, method.uniformity) = (None, None);
    let (from, to) = (method.integration.from_min, method.integration.to_min);
    let over = params["over_percent"].as_f64().unwrap_or(OVER);
    if !(0.0..=1000.0).contains(&over) {
        return Err("the smallest change to remark on is given in percent, from 0 to 1000".into());
    }
    // Neither run is a standard here, whatever it is elsewhere. The first says how both are measured.
    let mut runs = batch.runs;
    runs.iter_mut().for_each(|r| r.role = String::new());
    let ends = |s: &Signal| (s.start_min, s.time(s.values.len().max(1) - 1));
    let measured = |method: crate::engine::Method| -> Result<Vec<Side>, String> {
        let window = (method.integration.from_min.unwrap_or(f64::MIN), method.integration.to_min.unwrap_or(f64::MAX));
        let batch = Batch { method, runs: runs.clone(), saved: true };
        let found = engine.peaks_and_notes(&batch)?;
        Ok(found.into_iter().zip(&batch.runs).map(|((name, _, signal, peaks, notes), item)| {
            let (first, last) = ends(signal);
            Side {
                id: item.id, name, noise: noise(&signal.values), signal: signal.clone(), seen: (first.max(window.0), last.min(window.1)),
                peaks: peaks.into_iter().filter(|p| p.area > 0.0 && p.height > 0.0 && !p.dip).collect(),
                waves: notes.into_iter().filter(|n| n.starts_with("A regular ripple") || n.starts_with("The baseline swings")).collect(),
            }
        }).collect())
    };
    let mut sides = measured(method.clone())?;
    let mut b = sides.pop().ok_or("two runs are needed")?;
    let a = sides.pop().ok_or("two runs are needed")?;
    let sound = |s: &Signal| s.values.len() > 3 && s.step_min > 0.0 && s.step_min.is_finite() && s.start_min.is_finite();
    for s in [&a, &b] {
        if !sound(&s.signal) { return Err(format!("{} holds too few points to compare", s.name)) }
        if s.peaks.len() > MOST { return Err(format!("{} has {} peaks. More than {MOST} are noise, or no chromatogram", s.name, s.peaks.len())) }
    }
    if a.signal.axis != b.signal.axis {
        return Err(format!("{} is measured in {} and {} in {}. The two have no scale in common", a.name, a.signal.along(), b.name, b.signal.along()));
    }
    let along = a.signal.along().to_string();
    // Two sizes of one unit are one unit: what was read in AU is counted here in the mAU of the other.
    let (own_unit, turned) = (b.signal.units.clone(), in_units_of(&a.signal, &b.signal).filter(|k| *k != 1.0));
    let convert = |b: &mut Side| if let Some(k) = turned {
        b.signal.values.iter_mut().for_each(|v| *v *= k);
        b.signal.units.clone_from(&a.signal.units);
        b.noise *= k;
        for p in &mut b.peaks {
            (p.area, p.height) = (p.area * k, p.height * k);
            p.baseline.iter_mut().for_each(|v| *v *= k);
        }
    };
    convert(&mut b);
    // Areas in units that cannot be set against each other still have shares of the whole.
    let same_unit = comparable(&a.signal, &b.signal);
    if b.seen.1.min(a.seen.1) - b.seen.0.max(a.seen.0) <= 0.0 {
        return Err("The runs have no stretch of time in common".into());
    }
    for s in [&a, &b] {
        let held = ((s.seen.1 - s.seen.0) / s.signal.step_min).round() + 1.0;
        if held < 10.0 {
            return Err(format!("{} holds only {held} readings in the stretch to compare. Give a wider one", s.name));
        }
    }
    let span = (a.seen.1 - a.seen.0).max(b.seen.1 - b.seen.0);

    let mut widths: Vec<f64> = a.peaks.iter().chain(&b.peaks).filter_map(|p| p.width_half_min).filter(|w| *w > 0.0).collect();
    let step = a.signal.step_min.max(b.signal.step_min);
    let width = if widths.is_empty() { span / 100.0 } else { middle(&mut widths) }.min(span / 4.0).max(step);
    let tolerance = (0.9 * width).max(2.0 * step);
    let x = tall(&a.peaks, TALL);
    let wanted = params["line_up"].as_bool().unwrap_or(true);
    let lay = |b: &Side| { let y = tall(&b.peaks, TALL); if wanted { line_up(&x, &y, span, tolerance) } else { (Move::NONE, alike(&x, &y, Move::NONE, tolerance).0, 0, None) } };
    let (mut to_a, mut likeness, mut held, mut rival) = lay(&b);
    // A window says which peaks are meant, and in a run that comes later they come later.
    if held > 0 && (from.is_some() || to.is_some()) && [from, to].iter().flatten().any(|t| (to_a.back(*t) - t).abs() > 0.1 * width) {
        let mut moved = method.clone();
        moved.integration.from_min = from.map(|t| to_a.back(t));
        moved.integration.to_min = to.map(|t| to_a.back(t));
        let again = measured(moved)?.pop().ok_or("two runs are needed")?;
        if again.seen.1 > again.seen.0 {
            b = again;
            convert(&mut b);
            (to_a, likeness, held, rival) = lay(&b);
        }
    }
    let b = b;
    // The picture shows all that either run holds.
    let (low, high) = (a.seen.0.min(to_a.go(b.seen.0)), a.seen.1.max(to_a.go(b.seen.1)));
    let shown = high - low;
    let lined = wanted && held > 0;

    // Partners, with every peak at hand and each allowed its own width.
    let all = |s: &Side, m: Move| s.peaks.iter().map(|p| (m.go(p.retention_min), p.height)).collect::<Vec<_>>();
    let (xs, ys) = (all(&a, Move::NONE), all(&b, to_a));
    let widest = |p: &Peak| p.width_half_min.unwrap_or(width);
    let pairs: Vec<(usize, usize)> = match_peaks(&xs, &ys, tolerance).into_iter().filter(|(i, j)| (xs[*i].0 - ys[*j].0).abs() <= 0.9 * widest(&a.peaks[*i]).max(widest(&b.peaks[*j])).max(2.0 * step)).collect();

    // Does everything differ by one factor? Then it is the injection, and not the sample.
    let ratio = |(i, j): &(usize, usize)| b.peaks[*j].area / a.peaks[*i].area;
    // A peak that is cut off says nothing about how much was injected.
    let mut ratios: Vec<f64> = pairs.iter().filter(|(i, j)| !cut(&a.peaks[*i]) && !cut(&b.peaks[*j]) && a.doubt(&a.peaks[*i]) < 0.05 * a.peaks[*i].area && b.doubt(&b.peaks[*j]) < 0.05 * b.peaks[*j].area).map(ratio).collect();
    let good = ratios.len();
    // Where many peaks changed, each by its own factor, those that did not still share one: the largest
    // group that agrees. Another group half its size leaves it open which of the two is the injection.
    let near = |r: f64| ratios.iter().copied().filter(|q| (q / r).ln().abs() < 0.03).collect::<Vec<f64>>();
    let mut group = ratios.iter().map(|r| near(*r)).fold(vec![], |b: Vec<f64>, g| if g.len() > b.len() { g } else { b });
    let agree = group.len();
    let common = if good >= 3 { middle(&mut group) } else { 1.0 };
    let second = ratios.iter().filter(|r| (*r / common).ln().abs() > 0.06).map(|r| near(*r).len()).max().unwrap_or(0);
    let settled = good >= 3 && (3 * agree >= 2 * good || agree >= 4 && 10 * agree >= 3 * good && agree >= 2 * second);
    let factor = settled && (common - 1.0).abs() > 0.02;
    let open = good >= 3 && !settled && (middle(&mut ratios) - 1.0).abs() > 0.05;
    let taken_out = same_unit && factor && params["same_size"].as_bool().unwrap_or(true) || !same_unit;
    let (sum_a, sum_b) = (a.peaks.iter().map(|p| p.area).sum::<f64>(), b.peaks.iter().map(|p| p.area).sum::<f64>());
    // In units that do not compare, the whole of each run is what the two have in common.
    let size = if !same_unit { if factor { common } else if sum_a > 0.0 { sum_b / sum_a } else { 1.0 } } else if taken_out { common } else { 1.0 };

    let name_at = |t: f64| compounds.iter().map(|c| (c, (c.retention_min - t).abs())).filter(|(c, d)| *d <= c.window_min).min_by(|p, q| p.1.total_cmp(&q.1)).map(|(c, _)| c.name.clone());
    let called = |t: f64| name_at(t).unwrap_or_else(|| format!("the peak at {t:.2} {along}"));
    let share = |p: &Peak, sum: f64| if sum > 0.0 { 100.0 * p.area / sum } else { 0.0 };
    let cell = |s: &Side, p: &Peak, sum: f64| json!({ "at_min": p.retention_min, "area": p.area, "height": p.height, "share_percent": share(p, sum), "start_min": p.start_min, "end_min": p.end_min, "width_half_min": p.width_half_min, "doubt": s.doubt(p), "warnings": p.warnings });
    let mut rows: Vec<(f64, Value)> = vec![];
    for &(i, j) in &pairs {
        let (p, q) = (&a.peaks[i], &b.peaks[j]);
        let plain = 100.0 * (q.area / p.area - 1.0);
        let sized = 100.0 * (q.area / size / p.area - 1.0);
        let doubt = ((a.doubt(p) / p.area).powi(2) + (b.doubt(q) / q.area).powi(2)).sqrt() * 100.0;
        let far = sized.abs() > over;
        let clear = (q.area / size - p.area).abs() > CLEAR * (a.doubt(p).powi(2) + (b.doubt(q) / size).powi(2)).sqrt();
        let merged = |p: &Peak| p.resolution.is_some_and(|r| r < 1.0) || !p.shoulders.is_empty();
        // A peak that is cut off is larger than it says. Only that it is the larger one all the same is sure.
        let blind = match (cut(p), cut(q)) { (true, true) => true, (true, false) => sized > -over, (false, true) => sized < over, _ => false };
        let torn = !a.read(p.retention_min, 0.5 * widest(p)) || !b.read(q.retention_min, 0.5 * widest(q));
        let kind = if blind || torn && far { "uncertain" } else if !far || !clear { "same" } else if sized > 0.0 { "more" } else { "less" };
        let mut why = match kind {
            "uncertain" if blind => format!("It is cut off in {}, so how large it really is there is not known", if cut(p) && cut(q) { "both runs".to_string() } else if cut(p) { a.name.clone() } else { b.name.clone() }),
            "uncertain" => "Readings are missing under it, or it stands at the edge of what is compared".to_string(),
            "same" if far => format!("{} {}, which noise alone can do to a peak this small", percent(sized), if sized > 0.0 { "larger" } else { "smaller" }),
            "more" | "less" => format!("{} {}{}", percent(sized), if sized > 0.0 { "larger" } else { "smaller" }, if taken_out { " once the size of the whole run is taken out" } else { "" }),
            _ => String::new(),
        };
        if (kind == "more" || kind == "less") && (merged(p) || merged(q)) {
            why += ". It is merged with a neighbour, so part of this may be where the two were divided";
        }
        rows.push((xs[i].0, json!({ "kind": kind, "name": name_at(p.retention_min), "at_min": xs[i].0, "reference": cell(&a, p, sum_a), "run": cell(&b, q, sum_b), "change_percent": if same_unit { json!(plain) } else { Value::Null }, "sized_percent": sized, "late_min": ys[j].0 - xs[i].0, "doubt_percent": doubt, "why": why })));
    }
    // Peaks without a partner.
    let mut alone = |own: &Side, other: &Side, k: usize, at: f64, there: f64, scale: f64, new: bool| {
        let p = &own.peaks[k];
        let (word, sum) = if new { ("new", sum_b) } else { ("gone", sum_a) };
        let need = p.height * scale;
        let half = 0.5 * widest(p);
        let (kind, why) = if !other.read(there, half) {
            let gone = ends(&other.signal);
            let past = there - half < gone.0 || there + half > gone.1 || (there > other.seen.0 && there < other.seen.1);
            ("uncertain", if past { format!("{} was not recorded at that time", other.name) } else { format!("In {} it would stand outside the stretch that is compared", other.name) })
        } else if !other.waves.is_empty() {
            ("uncertain", format!("A regular wave was taken out of {}, and this peak may have gone with it", other.name))
        } else if own.peaks[k].area < CLEAR * own.doubt(p) || need < SEEN * other.noise {
            ("uncertain", "Too small to be sure that the other run does not hold it too".to_string())
        } else if let Some((i, height)) = other.room(there).filter(|(_, h)| *h >= 0.8 * need) {
            let t = other.peaks[i].retention_min;
            let t = if new { t } else { to_a.go(t) };
            let _ = height;
            ("uncertain", format!("It could be hidden under {}, which is there at that time in the other run", called(t)))
        } else if bump(&own.signal, p.retention_min, widest(p)).zip(bump(&other.signal, there, widest(p))).is_some_and(|(x, y)| x > 0.0 && y > 0.3 * x * scale) {
            ("uncertain", format!("{} rises at that time too, but not clearly enough to count as a peak", other.name))
        } else {
            (word, format!("{} of all peak area in {}. The other run shows nothing of it there", percent(share(p, sum)), own.name))
        };
        let c = cell(own, p, sum);
        rows.push((at, json!({ "kind": kind, "only_in": if new { "run" } else { "reference" }, "name": name_at(at), "at_min": at, "reference": if new { Value::Null } else { c.clone() }, "run": if new { c } else { Value::Null }, "change_percent": null, "sized_percent": null, "late_min": null, "doubt_percent": 100.0 * own.doubt(p) / p.area, "why": why })));
    };
    // Heights in the one, as large as the other would show them.
    let height_scale = size;
    for i in (0..a.peaks.len()).filter(|i| !pairs.iter().any(|p| p.0 == *i)) {
        alone(&a, &b, i, xs[i].0, to_a.back(xs[i].0), height_scale, false);
    }
    for j in (0..b.peaks.len()).filter(|j| !pairs.iter().any(|p| p.1 == *j)) {
        alone(&b, &a, j, ys[j].0, ys[j].0, 1.0 / height_scale, true);
    }
    rows.sort_by(|p, q| p.0.total_cmp(&q.0));
    let rows: Vec<Value> = rows.into_iter().map(|r| r.1).collect();

    // In words.
    let of = |k: &str| rows.iter().filter(|r| r["kind"] == k).collect::<Vec<_>>();
    let title = |r: &Value| r["name"].as_str().map(String::from).unwrap_or_else(|| format!("{:.2} {along}", r["at_min"].as_f64().unwrap_or(0.0)));
    let largest = |mut v: Vec<&Value>, by: &dyn Fn(&Value) -> f64, say: &dyn Fn(&Value) -> String| {
        v.sort_by(|p, q| by(q).total_cmp(&by(p)));
        let more = v.len().saturating_sub(4);
        let mut words: Vec<String> = v.iter().take(4).map(|r| say(r)).collect();
        if more > 0 { words.push(format!("{more} more")) }
        listed(&words)
    };
    let part = |r: &Value, k: &str| r[k]["share_percent"].as_f64().unwrap_or(0.0);
    let (new, gone, more, less, unsure) = (of("new"), of("gone"), of("more"), of("less"), of("uncertain"));
    let differ = new.len() + gone.len() + more.len() + less.len();
    let mut said = vec![];
    if a.peaks.is_empty() || b.peaks.is_empty() {
        said.push(format!("No peak was found in {}, so there is nothing to compare", if a.peaks.is_empty() && b.peaks.is_empty() { "either run" } else if a.peaks.is_empty() { a.name.as_str() } else { b.name.as_str() }));
    } else {
        said.push(match differ { 0 if !unsure.is_empty() => format!("No difference found in {} of {} peaks", rows.len() - unsure.len(), rows.len()), 0 => format!("No difference found in {} peaks", rows.len()), 1 => format!("1 of {} peaks differs", rows.len()), n => format!("{n} of {} peaks differ", rows.len()) });
        if !new.is_empty() { said.push(format!("New: {}", largest(new.clone(), &|r| part(r, "run"), &|r| format!("{} ({} of the area)", title(r), percent(part(r, "run")))))) }
        if !gone.is_empty() { said.push(format!("Gone: {}", largest(gone.clone(), &|r| part(r, "reference"), &|r| format!("{} ({} of the area)", title(r), percent(part(r, "reference")))))) }
        let by = |r: &Value| r["sized_percent"].as_f64().unwrap_or(0.0).abs();
        let much = |r: &Value| format!("{} by {}", title(r), percent(by(r)));
        if !more.is_empty() { said.push(format!("Larger: {}", largest(more.clone(), &by, &much))) }
        if !less.is_empty() { said.push(format!("Smaller: {}", largest(less.clone(), &by, &much))) }
        if !unsure.is_empty() { said.push(format!("Not sure about {}", if unsure.len() == 1 { title(unsure[0]) } else { format!("{} others", unsure.len()) })) }
    }
    let mid = (low + high) / 2.0;
    // What is good to know, and what to be careful about.
    let (mut facts, mut notes): (Vec<String>, Vec<String>) = (vec![], vec![]);
    // The part of the main peak is what a purity is.
    if let Some((r, p, q)) = rows.iter().filter(|r| r["reference"].is_object() && r["run"].is_object()).map(|r| (r, part(r, "reference"), part(r, "run"))).max_by(|x, y| x.1.total_cmp(&y.1)).filter(|(_, p, q)| *p >= 50.0 && (p - q).abs() >= 0.05) {
        facts.push(format!("{} makes up {p:.2}% of all peak area in {} and {q:.2}% in {}", capital(&title(r)), a.name, b.name));
    }
    if turned.is_some() {
        notes.push(format!("{} is recorded in {own_unit} and {} in {}. Its areas are given in {} here", b.name, a.name, a.signal.units, a.signal.units));
    }
    let clipped = pairs.iter().filter(|(i, j)| cut(&a.peaks[*i]) || cut(&b.peaks[*j])).count();
    if clipped > 0 {
        notes.push(format!("{clipped} of the shared peaks {} cut off, at the limit of the detector or the end of the run. {} true size is not known, and {} left out where the size of the injection is worked out", if clipped == 1 { "is" } else { "are" }, if clipped == 1 { "Its" } else { "Their" }, if clipped == 1 { "it is" } else { "they are" }));
    }
    for s in [&a, &b] {
        notes.extend(s.waves.iter().map(|w| format!("{}: {w}", s.name)));
        if let Some(g) = s.signal.gaps.first() {
            notes.push(format!("{}: readings are missing from {:.2} to {:.2} {along}{}", s.name, g[0], g[1], if s.signal.gaps.len() > 1 { format!(", and in {} more places", s.signal.gaps.len() - 1) } else { String::new() }));
        }
    }
    if open && same_unit {
        notes.push("The peaks differ by many different factors, so it cannot be told how much of that is the size of the injection. Nothing was taken out. An internal standard, or the same amount in both runs, settles it".into());
    }
    let swayed: Vec<String> = rows.iter().filter(|r| r["kind"] == "same" && r["sized_percent"].as_f64().is_some_and(|v| v.abs() > over)).take(3).map(|r| format!("{} by {}", title(r), percent(r["sized_percent"].as_f64().unwrap_or(0.0)))).collect();
    if !swayed.is_empty() {
        facts.push(format!("Counted as the same, because noise alone can do this: {}", listed(&swayed)));
    }
    if !same_unit {
        notes.push(format!("{} is recorded in {} and {} in {}. Areas in one cannot be set against areas in the other, so {}", a.name, a.signal.units, b.name, b.signal.units, if factor { "the runs are compared by the factor that most of their peaks share" } else { "each peak is compared as a part of its own run" }));
    } else if factor {
        facts.push(format!("Nearly every peak is about {} {}, like a {} injection or a {} sample. {}", percent(100.0 * (common - 1.0)), if common > 1.0 { "larger" } else { "smaller" }, if common > 1.0 { "larger" } else { "smaller" }, if common > 1.0 { "stronger" } else { "weaker" }, if taken_out { "That is taken out before the peaks are compared" } else { "It is left in, as you asked" }));
    }
    if !a.peaks.is_empty() && !b.peaks.is_empty() {
        if wanted && !lined {
            notes.push("The two patterns of peaks are too unlike to be laid on each other. They are compared at the times they were recorded, so a peak that only moved counts as gone and new".into());
        } else if let (true, Some(late)) = (lined, rival) {
            notes.push(format!("The runs can be laid on each other in another way that fits as well, with the second {:.2} {along} {}. Check that the right peaks stand beside each other, or compare without moving them", late.abs(), if late > 0.0 { "later" } else { "earlier" }));
        } else if lined && held < 3 {
            notes.push(format!("Only {held} peak{} hold the two together, so the times of the rest rest on little", if held == 1 { "" } else { "s" }));
        }
    }
    let late = to_a.back(mid) - mid;
    let mut out = json!({
        "verdict": format!("{}.", said.join(". ")), "differ": differ, "uncertain": unsure.len(), "peaks": rows, "notes": notes.iter().map(|n| format!("{n}.")).collect::<Vec<_>>(), "facts": facts.iter().map(|n| format!("{n}.")).collect::<Vec<_>>(),
        "reference": { "id": a.id, "name": a.name, "units": a.signal.units, "area": sum_a, "count": a.peaks.len(), "noise": a.noise },
        "run": { "id": b.id, "name": b.name, "units": b.signal.units, "area": sum_b, "count": b.peaks.len(), "noise": b.noise },
        "lined_up": lined, "other_way_min": rival.filter(|_| lined), "alike": likeness, "held_by": held, "late_min": late, "stretch_percent": 100.0 * (1.0 / to_a.by - 1.0), "at": to_a.at, "by": to_a.by,
        "size": size, "size_taken_out": taken_out, "over_percent": over, "measured_in": along, "from_min": low, "to_min": high,
    });
    if params["traces"] == true {
        let n = POINTS.min((shown / a.signal.step_min.min(b.signal.step_min)) as usize + 1).max(8);
        let step = shown / (n - 1) as f64;
        let clean = |s: &Side, m: Move, by: f64| -> Vec<Option<f64>> {
            let y = sample(&s.signal, m, low, step, n);
            let g = level(&y, &s.peaks.iter().map(|p| ((m.go(p.start_min) - low) / step, (m.go(p.end_min) - low) / step)).collect::<Vec<_>>());
            y.iter().zip(g).map(|(v, g)| v.is_finite().then(|| ((v - g) / by * 1e4).round() / 1e4)).collect()
        };
        out["grid"] = json!({ "start_min": low, "step_min": step, "points": n });
        out["trace"] = json!([clean(&a, Move::NONE, 1.0), clean(&b, to_a, size)]);
    }
    Ok(out)
}

// Example pairs to try it on --------------------------------------------

/// Name, time, area in the first run and in the second. Zero: not there.
type Part = (&'static str, f64, f64, f64);
struct Demo {
    name: &'static str,
    about: &'static str,
    runs: [&'static str; 2],
    units: &'static str,
    detector: &'static str,
    minutes: f64,
    step: f64,
    /// Width of the peaks (sigma) at the start and at the end, and their tail as a part of it.
    width: [f64; 2],
    tail: f64,
    /// Minutes the second run comes later, how much it is stretched, and how much more was injected.
    late: f64,
    stretch: f64,
    load: f64,
    noise: f64,
    /// Rise of the ground from start to end, as a gradient gives it.
    rise: f64,
    parts: &'static [Part],
}

/// Nothing here was measured. Times, sizes and faults are chosen, in the manner of such methods.
const DEMOS: [Demo; 6] = [
    Demo { name: "Peptide, heat stress", about: "A GLP-1 peptide fresh and after four weeks in the heat, reversed phase at 214 nm", runs: ["Peptide lot 21, fresh", "Peptide lot 21, 4 weeks at 40 C"], units: "mAU", detector: "214 nm", minutes: 30.0, step: 0.005, width: [0.055, 0.075], tail: 0.35, late: 0.15, stretch: 0.004, load: 1.0, noise: 0.06, rise: 38.0,
        parts: &[("Fragment 1-13", 7.42, 0.0, 62.0), ("Truncated", 12.05, 31.0, 32.0), ("Oxidised", 16.60, 45.0, 171.0), ("Deamidated", 18.02, 38.0, 118.0), ("Peptide", 18.85, 9200.0, 8790.0), ("D-isomer", 19.62, 52.0, 53.0), ("Dimer", 24.30, 18.0, 60.0)] },
    Demo { name: "Antibody, freeze and thaw", about: "A monoclonal antibody before and after five freeze and thaw cycles, size exclusion at 280 nm", runs: ["Antibody, before", "Antibody, after 5 freeze-thaw cycles"], units: "mAU", detector: "280 nm", minutes: 20.0, step: 0.0167, width: [0.24, 0.24], tail: 0.4, late: 0.0, stretch: 0.0, load: 1.0, noise: 0.02, rise: 0.0,
        parts: &[("Aggregate", 6.60, 0.0, 41.0), ("Dimer", 8.55, 72.0, 190.0), ("Monomer", 10.40, 5400.0, 5190.0), ("Fragment", 13.10, 40.0, 41.0), ("Buffer", 16.40, 260.0, 258.0)] },
    Demo { name: "Seized methamphetamine, two bags", about: "Do two seized samples share a source? Impurities and cutting agents by gas chromatography", runs: ["Exhibit 4A", "Exhibit 7C"], units: "pA", detector: "FID", minutes: 18.0, step: 0.0017, width: [0.014, 0.022], tail: 0.9, late: -0.02, stretch: 0.0, load: 0.82, noise: 0.03, rise: 3.0,
        parts: &[("Dimethyl sulfone", 3.12, 410.0, 0.0), ("Amphetamine", 5.21, 22.0, 22.4), ("Methamphetamine", 5.84, 3900.0, 3890.0), ("Impurity A", 7.35, 14.0, 14.2), ("Impurity B", 8.02, 9.5, 9.4), ("Tetracosane, internal standard", 11.90, 800.0, 803.0), ("Caffeine", 9.40, 0.0, 610.0), ("Impurity C", 13.44, 17.0, 17.1)] },
    Demo { name: "Ecstasy tablets, two batches", about: "MDMA in two batches of tablets with one stamp. Same press, same recipe? Gas chromatography", runs: ["Tablets, batch A", "Tablets, batch B"], units: "pA", detector: "FID", minutes: 20.0, step: 0.0017, width: [0.014, 0.022], tail: 0.9, late: 0.03, stretch: 0.0, load: 1.0, noise: 0.03, rise: 3.0,
        parts: &[("MDP2P", 6.92, 24.0, 0.0), ("MDA", 7.35, 18.0, 18.2), ("MDMA", 7.88, 4100.0, 2050.0), ("N-methyl-MDMA", 8.31, 12.0, 47.0), ("Caffeine", 9.62, 0.0, 1480.0), ("Tetracosane, internal standard", 12.40, 800.0, 802.0), ("Impurity D", 14.75, 9.0, 9.1)] },
    Demo { name: "Oligonucleotide, two syntheses", about: "A 21-mer from two syntheses, ion pair chromatography at 260 nm", runs: ["21-mer, synthesis 1", "21-mer, synthesis 2"], units: "mAU", detector: "260 nm", minutes: 25.0, step: 0.005, width: [0.05, 0.07], tail: 0.3, late: 0.08, stretch: 0.0, load: 1.1, noise: 0.05, rise: 12.0,
        parts: &[("n-3", 12.60, 40.0, 41.0), ("n-2", 13.10, 75.0, 76.0), ("n-1", 13.58, 210.0, 470.0), ("21-mer", 14.02, 6900.0, 6880.0), ("n+1", 14.42, 95.0, 96.0), ("Thioate loss", 11.30, 60.0, 60.5)] },
    Demo { name: "Nicotine liquid, label and content", about: "An e-liquid beside the brand it claims to be, reversed phase at 260 nm", runs: ["E-liquid, from the brand", "E-liquid, bought online"], units: "mAU", detector: "260 nm", minutes: 14.0, step: 0.004, width: [0.05, 0.08], tail: 0.8, late: 0.03, stretch: 0.0, load: 1.0, noise: 0.03, rise: 2.0,
        parts: &[("Nicotine N-oxide", 2.85, 14.0, 88.0), ("Cotinine", 4.10, 9.0, 9.1), ("Nicotine", 6.02, 1450.0, 1010.0), ("Myosmine", 7.20, 11.0, 11.2), ("Vanillin", 8.45, 320.0, 322.0), ("Ethyl vanillin", 9.80, 0.0, 240.0), ("Benzoic acid", 11.60, 500.0, 497.0)] },
];

impl Demo {
    fn made(&self) -> Value {
        let runs: Vec<Value> = (0..2).map(|which| {
            let mut state = (which as u64 + 7 + self.minutes as u64 * 31).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut even = || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; (state >> 11) as f64 / (1u64 << 53) as f64 };
            for _ in 0..20 { even(); }
            let n = (self.minutes / self.step) as usize + 1;
            let second = which == 1;
            let mut v: Vec<f64> = (0..n).map(|i| { let part = i as f64 / n as f64; 1.5 + self.rise * part * part * (3.0 - 2.0 * part) }).collect();
            for (_, t, first, other) in self.parts {
                let (area, t) = if second { (other * self.load, t * (1.0 + self.stretch) + self.late) } else { (*first, *t) };
                if area <= 0.0 { continue }
                // A bell passed through a first-order tail, with its area made exact.
                let w = self.width[0] + (self.width[1] - self.width[0]) * t / self.minutes;
                let k = libm::exp(-self.step / (self.tail * w));
                let mut y = 0.0;
                let shape: Vec<f64> = (0..n).map(|i| { let z = (i as f64 * self.step - t + self.tail * w) / w; y = k * y + (1.0 - k) * libm::exp(-0.5 * z * z); y }).collect();
                let sum = shape.iter().sum::<f64>() * self.step * 60.0;
                v.iter_mut().zip(&shape).for_each(|(v, s)| *v += s * area / sum);
            }
            let mut text = format!("Time (min),{} ({})\n", self.detector, self.units);
            for (i, y) in v.iter().enumerate() {
                let normal = (0..12).map(|_| even()).sum::<f64>() - 6.0;
                text += &format!("{:.4},{:.4}\n", i as f64 * self.step, y + self.noise * normal);
            }
            json!({ "name": format!("{}.csv", self.runs[which]), "text": text })
        }).collect();
        json!({ "name": self.name, "about": self.about, "runs": runs, "compounds": self.parts.iter().map(|p| json!({ "name": p.0, "retention_min": p.1, "window_min": 3.0 * self.width[1] })).collect::<Vec<_>>(), "truth": self.parts.iter().map(|p| json!({ "name": p.0, "at_min": p.1, "reference": p.2, "run": p.3 * self.load })).collect::<Vec<_>>() })
    }
}
