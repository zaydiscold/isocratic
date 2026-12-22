//! Peak finding and integration: slope detection, straight baselines and
//! drop lines at valleys, or curves fitted to each merged peak.
use crate::fit::{separate, Curve};
use crate::model::Signal;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Width at half height of the narrowest peak of interest, in minutes.
    pub peak_width_min: f64,
    /// Slope that starts a peak, in signal units per minute. Estimated from noise when absent.
    pub slope: Option<f64>,
    /// Smallest height kept, in signal units. Estimated from noise and baseline wander when absent.
    pub min_height: Option<f64>,
    /// Peaks with an apex outside this window are left out, in minutes.
    pub from_min: Option<f64>,
    pub to_min: Option<f64>,
    pub overlap: Overlap,
}

/// What to do where peaks run into each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Overlap {
    /// Cut at the lowest point between them, as most software does.
    #[default]
    Drop,
    /// Fit a curve to each, so every peak keeps its own tail. Falls back to the cut when the
    /// curves do not describe the trace.
    Fit,
}

/// A change made by hand. The raw trace never changes; edits replay on top of it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Edit {
    /// One peak between two times, on a straight baseline. Replaces any peak whose apex is inside.
    Set { start_min: f64, end_min: f64 },
    /// Drops every peak whose apex is inside.
    Remove { start_min: f64, end_min: f64 },
    /// Cuts the peak that covers this time in two with a drop line.
    Split { at_min: f64 },
}

impl Default for Settings {
    fn default() -> Self {
        Settings { peak_width_min: 0.08, slope: None, min_height: None, from_min: None, to_min: None, overlap: Overlap::Drop }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Peak {
    pub start_min: f64,
    pub retention_min: f64,
    pub end_min: f64,
    pub height: f64,
    /// Signal units times seconds.
    pub area: f64,
    pub width_half_min: Option<f64>,
    /// How each side meets its neighbour: B for baseline, V for valley. "Fit" for a fitted curve.
    pub kind: String,
    /// Baseline level under the start and end.
    pub baseline: [f64; 2],
    /// Set by hand rather than found automatically.
    pub manual: bool,
    /// USP plate count from the width at half height.
    pub plates: Option<f64>,
    /// USP tailing factor at 5% of height.
    pub tailing: Option<f64>,
    /// Back over front at 10% of height.
    pub asymmetry: Option<f64>,
    /// USP resolution from the peak before this one.
    pub resolution: Option<f64>,
    /// USP signal to noise, twice the height over peak-to-peak noise nearby.
    pub signal_to_noise: Option<f64>,
    /// Length of the noise stretch behind it, in widths at half height.
    pub noise_widths: Option<f64>,
    pub retention_factor: Option<f64>,
    pub area_percent: f64,
    pub warnings: Vec<String>,
    /// The fitted curve as time and signal, for peaks that were separated by fitting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<Vec<[f64; 2]>>,
}

/// Finds peaks, replays edits, then works out the measures that depend on neighbours.
pub fn analyse(sig: &Signal, set: &Settings, edits: &[Edit], void_min: Option<f64>) -> Vec<Peak> {
    complete(sig, set, find(sig, set), edits, void_min)
}

/// The part that depends only on the trace and the settings.
pub fn find(sig: &Signal, set: &Settings) -> Vec<Peak> {
    // Only the chosen window is searched, so nothing outside it can bend a baseline or the noise.
    let (a, b) = (set.from_min.map_or(0, |t| index(sig, t)), set.to_min.map_or(sig.values.len().saturating_sub(1), |t| index(sig, t)));
    let mut peaks = match sig.values.get(a..=b) {
        Some(part) if b > a => integrate(&Signal { start_min: sig.time(a), values: part.to_vec(), ..sig.clone() }, set),
        _ => vec![],
    };
    // A rise already under way at the first point has no visible start, so its area means nothing.
    if a == 0 {
        peaks.retain(|p| p.start_min > sig.time(2));
    }
    if set.overlap == Overlap::Fit {
        unmerge(sig, set, &mut peaks);
    }
    peaks
}

/// The quick part: hand edits, then everything that depends on neighbours.
pub fn complete(sig: &Signal, set: &Settings, mut peaks: Vec<Peak>, edits: &[Edit], void_min: Option<f64>) -> Vec<Peak> {
    for e in edits {
        apply(sig, set, &mut peaks, e);
    }
    peaks.sort_by(|a, b| a.retention_min.total_cmp(&b.retention_min));
    finish(sig, set, &mut peaks, void_min);
    peaks
}

fn index(sig: &Signal, t: f64) -> usize {
    (((t - sig.start_min) / sig.step_min).round().max(0.0) as usize).min(sig.values.len().saturating_sub(1))
}

fn apply(sig: &Signal, set: &Settings, peaks: &mut Vec<Peak>, e: &Edit) {
    let inside = |p: &Peak, a: f64, b: f64| p.retention_min >= a.min(b) && p.retention_min <= a.max(b);
    let half = ((set.peak_width_min / sig.step_min / 2.0).round() as usize).clamp(2, 200);
    match *e {
        Edit::Remove { start_min, end_min } => peaks.retain(|p| !inside(p, start_min, end_min)),
        Edit::Set { start_min, end_min } => {
            let (a, b) = (index(sig, start_min.min(end_min)), index(sig, start_min.max(end_min)));
            if b < a + 3 {
                return;
            }
            peaks.retain(|p| !inside(p, start_min, end_min));
            let (s, _) = smooth(&sig.values, half);
            let (ya, yb) = (s[a], s[b]);
            let line = |i: usize| ya + (yb - ya) * (i as f64 - a as f64) / (b - a) as f64;
            let mut p = measure(sig, &s, Span { start: a, apex: a, end: b }, &line, "MM".into());
            p.manual = true;
            peaks.push(p);
        }
        Edit::Split { at_min } => {
            let Some(k) = peaks.iter().position(|p| at_min > p.start_min && at_min < p.end_min) else { return };
            let p = peaks[k].clone();
            let (a, m, b) = (index(sig, p.start_min), index(sig, at_min), index(sig, p.end_min));
            if m < a + 2 || b < m + 2 {
                return;
            }
            let (s, _) = smooth(&sig.values, half);
            let line = |i: usize| p.baseline[0] + (p.baseline[1] - p.baseline[0]) * (i as f64 - a as f64) / (b - a) as f64;
            peaks.remove(k);
            for (x, y, kind) in [(a, m, "MV"), (m, b, "VM")] {
                let mut q = measure(sig, &s, Span { start: x, apex: x, end: y }, &line, kind.into());
                q.manual = true;
                peaks.push(q);
            }
        }
    }
}

/// Replaces the cut between touching peaks with a fitted curve for each of them.
fn unmerge(sig: &Signal, set: &Settings, peaks: &mut [Peak]) {
    let room = ((set.peak_width_min / sig.step_min) as usize).max(4);
    let noise = noise(&sig.values);
    let mut a = 0;
    while a < peaks.len() {
        let mut b = a;
        while b + 1 < peaks.len() && peaks[b].end_min == peaks[b + 1].start_min {
            b += 1;
        }
        let next = b + 1;
        if (2..=8).contains(&(next - a)) {
            // A little of the quiet trace on both sides holds the baseline in place.
            let before = if a > 0 { index(sig, peaks[a - 1].end_min) } else { index(sig, set.from_min.unwrap_or(f64::MIN)) };
            let after = peaks.get(next).map_or_else(|| index(sig, set.to_min.unwrap_or(f64::MAX)), |p| index(sig, p.start_min));
            let from = index(sig, peaks[a].start_min).saturating_sub(room).max(before);
            let to = (index(sig, peaks[b].end_min) + room).min(after);
            // Neighbouring points are averaged down to about 25 across the narrowest peak. That keeps
            // the information, evens out the noise and makes the fit quick.
            let narrow = peaks[a..next].iter().filter_map(|p| p.width_half_min).fold(f64::MAX, f64::min) / sig.step_min;
            let every = ((narrow / 25.0) as usize).clamp(1, 1000);
            let (t, y): (Vec<f64>, Vec<f64>) = sig.values[from..=to].chunks_exact(every).enumerate()
                .map(|(k, v)| (sig.time(from + k * every) + (every - 1) as f64 / 2.0 * sig.step_min, v.iter().sum::<f64>() / every as f64)).unzip();
            let guess: Vec<Curve> = peaks[a..next].iter().map(|p| {
                let sigma = p.width_half_min.map_or((p.end_min - p.start_min) / 5.0, |w| w / 2.6);
                Curve { area: p.area.max(1e-9) / 60.0, centre: p.retention_min - 0.2 * sigma, sigma, tau: 0.4 * sigma }
            }).collect();
            let smallest = peaks[a..next].iter().map(|p| p.height).fold(f64::MAX, f64::min);
            match separate(&t, &y, &guess).filter(|f| f.left_over <= (1.3 * noise / (every as f64).sqrt()).max(0.01 * smallest)) {
                Some(f) => {
                    let base = |x: f64| f.base.0 + f.base.1 * (x - t[0]);
                    for (p, c) in peaks[a..next].iter_mut().zip(&f.curves) {
                        let (top, height) = c.top();
                        let sides = |part| c.sides(part);
                        let ((l, r), (l5, r5), (l10, r10), (l0, r0)) = (sides(0.5), sides(0.05), sides(0.1), sides(0.002));
                        p.retention_min = top;
                        p.height = height;
                        p.area = c.area * 60.0;
                        p.width_half_min = Some(l + r);
                        p.plates = Some(5.54 * (top / (l + r)).powi(2));
                        p.tailing = Some((l5 + r5) / (2.0 * l5));
                        p.asymmetry = Some(r10 / l10);
                        p.baseline = [base(p.start_min), base(p.end_min)];
                        p.kind = "Fit".into();
                        p.outline = Some((0..=80).map(|k| top - l0 + (l0 + r0) * k as f64 / 80.0).map(|x| [x, base(x) + c.at(x)]).collect());
                    }
                }
                None => peaks[a..next].iter_mut().for_each(|p| p.warnings.push("Fitted curves did not match these merged peaks, so they were cut at the valley instead".into())),
            }
        }
        a = next;
    }
}

fn finish(sig: &Signal, set: &Settings, peaks: &mut [Peak], void_min: Option<f64>) {
    let total: f64 = peaks.iter().map(|p| p.area).filter(|a| *a > 0.0).sum();
    let mut busy: Vec<(f64, f64)> = peaks.iter().map(|p| (p.start_min, p.end_min)).collect();
    busy.extend(set.from_min.map(|t| (f64::MIN, t)));
    busy.extend(set.to_min.map(|t| (t, f64::MAX)));
    for k in 0..peaks.len() {
        let before = (k > 0).then(|| (peaks[k - 1].retention_min, peaks[k - 1].width_half_min));
        let p = &mut peaks[k];
        p.area_percent = if total > 0.0 { p.area.max(0.0) / total * 100.0 } else { 0.0 };
        p.retention_factor = void_min.filter(|t| *t > 0.0).map(|t| (p.retention_min - t) / t);
        p.resolution = before.and_then(|(t, w)| Some(1.18 * (p.retention_min - t) / (w? + p.width_half_min?)));
        // Ph. Eur. 2.2.46 asks for 20 widths and allows 5. Shorter ones serve crowded runs and are reported as such.
        let noise = p.width_half_min.and_then(|w| [20.0, 10.0, 5.0, 3.0, 2.0].iter().find_map(|m| quiet_noise(sig, &busy, p.retention_min, m * w, (15.0 + m / 2.0) * w).map(|h| (h, *m))));
        p.signal_to_noise = noise.map(|(h, _)| 2.0 * p.height / h);
        p.noise_widths = noise.map(|(_, m)| m);
        if p.width_half_min.is_some_and(|w| w / sig.step_min < 6.0) {
            p.warnings.push("Too few points across this peak for a dependable area".into());
        }
        if flat_top(sig, p) {
            p.warnings.push("Flat top. The detector may have been saturated".into());
        }
        if in_dip(sig, p) {
            p.warnings.push("Baseline starts or ends inside a negative dip, so do not rely on this area".into());
        }
        if p.resolution.is_some_and(|r| r < 1.5) {
            p.warnings.push("Not fully separated from the peak before it".into());
        }
    }
}

/// Peak-to-peak noise in the nearest stretch without peaks, after removing its slope.
fn quiet_noise(sig: &Signal, spans: &[(f64, f64)], at: f64, len_min: f64, reach_min: f64) -> Option<f64> {
    let n = sig.values.len();
    let len = ((len_min / sig.step_min) as usize).clamp(20, n / 3);
    let mut best: Option<(f64, usize)> = None;
    for a in (0..n.saturating_sub(len)).step_by((len / 4).max(1)) {
        let (x, y) = (sig.time(a), sig.time(a + len));
        if spans.iter().any(|s| s.0 < y && s.1 > x) {
            continue;
        }
        let far = ((x + y) / 2.0 - at).abs();
        if far <= reach_min && best.map_or(true, |b| far < b.0) {
            best = Some((far, a));
        }
    }
    let part = &sig.values[best?.1..best?.1 + len];
    let m = (len as f64 - 1.0) / 2.0;
    let mean = part.iter().sum::<f64>() / len as f64;
    let (mut xy, mut xx) = (0.0, 0.0);
    for (i, v) in part.iter().enumerate() {
        xy += (i as f64 - m) * (v - mean);
        xx += (i as f64 - m).powi(2);
    }
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for (i, v) in part.iter().enumerate() {
        let r = v - mean - xy / xx * (i as f64 - m);
        lo = lo.min(r);
        hi = hi.max(r);
    }
    (hi > lo).then_some(hi - lo)
}

fn flat_top(sig: &Signal, p: &Peak) -> bool {
    let part = &sig.values[index(sig, p.start_min)..=index(sig, p.end_min)];
    let max = part.iter().cloned().fold(f64::MIN, f64::max);
    let mut run = 0;
    part.iter().any(|v| {
        run = if (max - v).abs() <= p.height.abs() * 1e-6 { run + 1 } else { 0 };
        run >= 5
    })
}

fn in_dip(sig: &Signal, p: &Peak) -> bool {
    let near = |t: f64| {
        let mut v = sig.values[index(sig, t - 2.0)..=index(sig, t + 2.0)].to_vec();
        let mid = v.len() / 2;
        *v.select_nth_unstable_by(mid, f64::total_cmp).1
    };
    let limit = (0.25 * p.height).max(20.0 * noise(&sig.values));
    p.baseline[0] < near(p.start_min) - limit || p.baseline[1] < near(p.end_min) - limit
}

/// Noise as a standard deviation, from second differences so drift and peaks barely count.
pub fn noise(y: &[f64]) -> f64 {
    let mut d: Vec<f64> = y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).collect();
    if d.is_empty() {
        return 0.0;
    }
    let mid = d.len() / 2;
    let m = *d.select_nth_unstable_by(mid, f64::total_cmp).1;
    m / 0.674_489_750_2 / 6f64.sqrt()
}

/// Standard deviation estimated from the median absolute deviation.
fn spread(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mid = v.len() / 2;
    let mut a = v.to_vec();
    let m = *a.select_nth_unstable_by(mid, f64::total_cmp).1;
    a.iter_mut().for_each(|x| *x = (*x - m).abs());
    *a.select_nth_unstable_by(mid, f64::total_cmp).1 / 0.674_489_750_2
}

/// Quadratic Savitzky-Golay smoothing and slope per point. The window shrinks at the ends.
fn smooth(y: &[f64], half: usize) -> (Vec<f64>, Vec<f64>) {
    let n = y.len();
    let (mut s, mut d) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let m = half.min(i).min(n - 1 - i);
        if m == 0 {
            s.push(y[i]);
            d.push(0.0);
            continue;
        }
        let mf = m as f64;
        let norm = (2.0 * mf - 1.0) * (2.0 * mf + 1.0) * (2.0 * mf + 3.0) / 3.0;
        let (mut a, mut b, mut sq) = (0.0, 0.0, 0.0);
        for k in 0..=2 * m {
            let x = k as f64 - mf;
            let v = y[i + k - m];
            a += (3.0 * mf * mf + 3.0 * mf - 1.0 - 5.0 * x * x) / norm * v;
            b += x * v;
            sq += x * x;
        }
        s.push(a);
        d.push(b / sq);
    }
    (s, d)
}

#[derive(Clone, Copy)]
struct Span {
    start: usize,
    apex: usize,
    end: usize,
}

/// Follows the slope: rise, apex, fall, then baseline or the next rise.
fn walk(d: &[f64], up: f64, low: f64, quiet: usize) -> Vec<Span> {
    let n = d.len();
    let mut spans: Vec<Span> = vec![];
    let mut i = 0;
    while i + 3 < n {
        if !(d[i] > up && d[i + 1] > up && d[i + 2] > up) {
            i += 1;
            continue;
        }
        let floor = spans.last().map_or(0, |p| p.end);
        let mut start = i;
        while start > floor && d[start - 1] > low {
            start -= 1;
        }
        let mut apex = i + 2;
        while apex + 1 < n && d[apex] > 0.0 {
            apex += 1;
        }
        let mut end = apex;
        let mut calm = 0;
        while end + 1 < n {
            end += 1;
            if d[end] > low && d[(end + 1).min(n - 1)] > low {
                break;
            }
            calm = if d[end] > -low { calm + 1 } else { 0 };
            if calm >= quiet {
                end -= quiet - 1;
                break;
            }
        }
        spans.push(Span { start, apex, end });
        i = end.max(apex + 1);
    }
    spans
}

/// Moves the edge of a peak in when its outer part is only drift. The drift line is learned from
/// the outer part of the longest straight stretch, carried inwards, and left where the peak rises
/// off it. A valley between two peaks is not straight, so it stays.
fn trim(s: &[f64], edge: usize, apex: usize, least: usize, level: f64) -> usize {
    let at = |k: usize| if edge > apex { edge - k } else { edge + k };
    let side = edge.abs_diff(apex);
    // A peak still has something to lose within four half widths of its top.
    let half_way = (s[apex] + s[edge]) / 2.0;
    let keep = 4 * (0..side).find(|k| s[at(side - k)] < half_way).unwrap_or(side);
    if keep >= side {
        return edge;
    }
    let straight = |len: usize| {
        let (from, to) = (s[at(0)], s[at(len)]);
        (1..len).all(|k| (s[at(k)] - from - (to - from) * k as f64 / len as f64).abs() <= 4.0 * level)
    };
    let (mut good, mut bad) = (least, side);
    if good >= bad || !straight(good) {
        return edge;
    }
    while bad - good > 1 {
        let mid = (good + bad) / 2;
        if straight(mid) { good = mid } else { bad = mid }
    }
    let outer = (good * 2 / 3).max(2);
    let mid = (outer as f64 - 1.0) / 2.0;
    let mean = (0..outer).map(|k| s[at(k)]).sum::<f64>() / outer as f64;
    let (xy, xx) = (0..outer).fold((0.0, 0.0), |(a, b), k| (a + (k as f64 - mid) * s[at(k)], b + (k as f64 - mid).powi(2)));
    let off = |k: usize| s[at(k)] - mean - xy / xx * (k as f64 - mid);
    let mut leave = outer;
    while leave < side && off(leave) < 1.5 * level {
        leave += 1;
    }
    at(leave.min(side - keep))
}

pub fn integrate(sig: &Signal, set: &Settings) -> Vec<Peak> {
    let y = &sig.values;
    let n = y.len();
    let half = ((set.peak_width_min / sig.step_min / 2.0).round() as usize).clamp(2, 200);
    if n < 4 * half {
        return vec![];
    }
    // A synthetic or heavily filtered trace can have no noise at all. Without a floor every
    // slope would count as a rise and one peak would take the whole run.
    let (top, bottom) = y.iter().fold((f64::MIN, f64::MAX), |(a, b), v| (a.max(*v), b.min(*v)));
    let sigma = noise(y).max(1e-6 * (top - bottom));
    let (s, d) = smooth(y, half);
    let sq: f64 = (1..=half).map(|k| 2.0 * (k * k) as f64).sum();
    // Real baselines also wander slowly, which fast noise alone does not show.
    let steps: Vec<f64> = s.windows(2 * half + 1).map(|w| w[2 * half] - w[0]).collect();
    let wander = spread(&steps);
    let auto = (4.0 * sigma / sq.sqrt()).max(3.0 * spread(&d));
    let up = set.slope.map(|v| v * sig.step_min).unwrap_or(auto).max(f64::MIN_POSITIVE);
    let low = up / 3.0;
    let min_height = set.min_height.unwrap_or((10.0 * sigma).max(3.0 * wander));

    let mut spans = walk(&d, up, low, half);
    // A wider pass finds broad humps and follows long tails that look flat up close.
    let wide = (3 * half).min(n / 8);
    if set.slope.is_none() && wide > half {
        let (_, dw) = smooth(y, wide);
        let up_wide = 3.0 * spread(&dw).max(sigma / (1..=wide).map(|k| 2.0 * (k * k) as f64).sum::<f64>().sqrt());
        for p in walk(&dw, up_wide, up_wide / 3.0, wide) {
            let inside: Vec<usize> = (0..spans.len()).filter(|&k| spans[k].apex >= p.start && spans[k].apex <= p.end).collect();
            match (inside.first(), inside.last()) {
                (Some(&a), Some(&b)) => {
                    let left = if a > 0 { spans[a - 1].end } else { 0 };
                    let right = spans.get(b + 1).map_or(n - 1, |q| q.start);
                    spans[a].start = spans[a].start.min(p.start.max(left));
                    spans[b].end = spans[b].end.max(p.end.min(right));
                }
                _ => {
                    let at = spans.partition_point(|q| q.apex < p.start);
                    let left = if at > 0 { spans[at - 1].end } else { 0 };
                    let right = spans.get(at).map_or(n - 1, |q| q.start);
                    let q = Span { start: p.start.max(left), apex: p.apex, end: p.end.min(right) };
                    if q.start < q.apex && q.apex < q.end {
                        spans.insert(at, q);
                    }
                }
            }
        }
    }

    // Drift looks like a very long flank. Where the outer part of a peak is a straight line, it is drift.
    let level = sigma * ((3 * half * half + 3 * half - 1) as f64 / ((2 * half - 1) * (2 * half + 1) * (2 * half + 3)) as f64 * 3.0).sqrt();
    for p in spans.iter_mut() {
        p.end = trim(&s, p.end, p.apex, 2 * half, level);
        p.start = trim(&s, p.start, p.apex, 2 * half, level);
    }

    // Small bumps join the neighbour they touch, or go.
    let mut k = 0;
    while k < spans.len() {
        let p = spans[k];
        let rise = s[p.apex] - s[p.start].max(s[p.end]);
        if rise >= min_height.min(3.0 * sigma.max(f64::MIN_POSITIVE)) && s[p.apex] - s[p.start].min(s[p.end]) >= min_height {
            k += 1;
            continue;
        }
        if k > 0 && spans[k - 1].end == p.start && s[p.start] - s[p.end] > low {
            spans[k - 1].end = p.end;
        } else if k + 1 < spans.len() && spans[k + 1].start == p.end && s[p.end] - s[p.start] > low {
            spans[k + 1].start = p.start;
        }
        spans.remove(k);
    }

    // Touching peaks share one baseline. Where the trace dips below it, the baseline breaks there.
    let mut groups: Vec<(usize, usize)> = vec![];
    for k in 0..spans.len() {
        match groups.last_mut() {
            Some(g) if spans[g.1].end == spans[k].start => g.1 = k,
            _ => groups.push((k, k)),
        }
    }
    let mut out = vec![];
    while let Some((a, b)) = (!groups.is_empty()).then(|| groups.remove(0)) {
        let (gs, ge) = (spans[a].start, spans[b].end);
        let line = |i: usize| s[gs] + (s[ge] - s[gs]) * (i - gs) as f64 / (ge - gs).max(1) as f64;
        let worst = (a..b)
            .map(|k| (k, s[spans[k].end] - line(spans[k].end)))
            .min_by(|p, q| p.1.total_cmp(&q.1));
        if let Some((k, _)) = worst.filter(|w| w.1 < -sigma) {
            groups.insert(0, (k + 1, b));
            groups.insert(0, (a, k));
            continue;
        }
        for k in a..=b {
            let kind = format!("{}{}", if k == a { 'B' } else { 'V' }, if k == b { 'B' } else { 'V' });
            out.push(measure(sig, &s, spans[k], &line, kind));
        }
    }
    out
}

fn measure(sig: &Signal, s: &[f64], p: Span, line: &dyn Fn(usize) -> f64, kind: String) -> Peak {
    let y = &sig.values;
    let net = |i: usize| y[i] - line(i);
    let area: f64 = (p.start..p.end).map(|i| (net(i) + net(i + 1)) / 2.0).sum::<f64>() * sig.step_min * 60.0;
    let top = (p.start..=p.end).max_by(|&a, &b| (s[a] - line(a)).total_cmp(&(s[b] - line(b)))).unwrap_or(p.apex);
    // A parabola through the top three points places the apex between samples.
    let (mut shift, mut height) = (0.0, net(top));
    if top > p.start && top < p.end {
        let (l, c, r) = (net(top - 1), net(top), net(top + 1));
        let bend = l - 2.0 * c + r;
        if bend < 0.0 && ((l - r) / (2.0 * bend)).abs() <= 1.0 {
            shift = (l - r) / (2.0 * bend);
            height = c - (l - r) * shift / 4.0;
        }
    }
    let cross = |from: usize, to: usize, part: f64| -> Option<f64> {
        let level = height * part;
        let step: isize = if to > from { 1 } else { -1 };
        let mut i = from as isize;
        while i != to as isize {
            let (a, b) = (net(i as usize), net((i + step) as usize));
            if a >= level && b < level {
                return Some(i as f64 + step as f64 * (a - level) / (a - b));
            }
            i += step;
        }
        None
    };
    let apex = top as f64 + shift;
    // Front and back distances from the apex, in points.
    let sides = |part: f64| Some((apex - cross(top, p.start, part)?, cross(top, p.end, part)? - apex));
    let width = sides(0.5).map(|(f, b)| (f + b) * sig.step_min);
    let retention = sig.time(top) + shift * sig.step_min;
    Peak {
        start_min: sig.time(p.start),
        retention_min: retention,
        end_min: sig.time(p.end),
        height,
        area,
        width_half_min: width,
        kind,
        baseline: [line(p.start), line(p.end)],
        manual: false,
        plates: width.map(|w| 5.54 * (retention / w).powi(2)),
        tailing: sides(0.05).filter(|s| s.0 > 0.0).map(|(f, b)| (f + b) / (2.0 * f)),
        asymmetry: sides(0.1).filter(|s| s.0 > 0.0).map(|(f, b)| b / f),
        resolution: None,
        signal_to_noise: None, noise_widths: None,
        retention_factor: None,
        area_percent: 0.0,
        warnings: vec![],
        outline: None,
    }
}
