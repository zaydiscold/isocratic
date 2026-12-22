//! Peak finding and integration: slope detection, straight baselines and
//! drop lines at valleys.
use crate::model::Signal;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    /// Width at half height of the narrowest peak of interest, in minutes.
    pub peak_width_min: f64,
    /// Slope that starts a peak, in signal units per minute. Estimated from noise when absent.
    pub slope: Option<f64>,
    /// Smallest height kept, in signal units. Estimated from noise and baseline wander when absent.
    pub min_height: Option<f64>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { peak_width_min: 0.08, slope: None, min_height: None }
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
    /// How each side meets its neighbour: B for baseline, V for valley.
    pub kind: String,
    /// Baseline level under the start and end.
    pub baseline: [f64; 2],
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

pub fn integrate(sig: &Signal, set: &Settings) -> Vec<Peak> {
    let y = &sig.values;
    let n = y.len();
    let half = ((set.peak_width_min / sig.step_min / 2.0).round() as usize).clamp(2, 200);
    if n < 4 * half {
        return vec![];
    }
    let sigma = noise(y);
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
    let cross = |from: usize, to: usize| -> Option<f64> {
        let step: isize = if to > from { 1 } else { -1 };
        let mut i = from as isize;
        while i != to as isize {
            let (a, b) = (net(i as usize), net((i + step) as usize));
            if a >= height / 2.0 && b < height / 2.0 {
                return Some(i as f64 + step as f64 * (a - height / 2.0) / (a - b));
            }
            i += step;
        }
        None
    };
    let width = cross(top, p.end).zip(cross(top, p.start)).map(|(r, l)| (r - l) * sig.step_min);
    Peak {
        start_min: sig.time(p.start),
        retention_min: sig.time(top) + shift * sig.step_min,
        end_min: sig.time(p.end),
        height,
        area,
        width_half_min: width,
        kind,
        baseline: [line(p.start), line(p.end)],
    }
}
