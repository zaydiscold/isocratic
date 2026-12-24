//! Many runs side by side: lined up in time, matched peak by peak, and what stands out.
//!
//! A run may be moved, and stretched evenly from end to end. It is never bent. Free warping makes
//! any two runs look alike, so what it finds proves nothing.
use crate::{engine::{side_by_side, Batch, Engine}, integrate::{noise, Peak}, model::Signal};
use serde_json::{json, Value};
use std::collections::HashMap;

/// Points in the common time grid, and in the coarser one for the search among all pairs.
const FINE: usize = 3000;
const COARSE: usize = 1024;
/// More runs than this are each compared with their neighbours in the sequence only.
const PAIRS: usize = 300;
const MOST: usize = 2000;
/// How far a run may move, as a part of the time compared, and how much it may be stretched.
const REACH: f64 = 0.03;
const STRETCH: f64 = 0.05;
/// Below this likeness two runs are not lined up with each other.
const ALIKE: f64 = 0.70;
/// Above this one the mirror image is not asked. One peak in the middle is its own mirror image.
const SURE: f64 = 0.95;
/// Fewer reference runs than this show what is different, but nothing is judged by them.
pub const FEW: usize = 5;
/// The usual band: so many standard deviations, times the noise, and part of the signal.
const SPREAD: f64 = 3.0;
const NOISE: f64 = 4.0;
const PART: f64 = 0.04;
/// The band holds this many times the largest departure of the typical reference run.
const ROOM: f64 = 1.5;
/// Signal outside everything the reference runs show, in percent of the run: never remarked on below this.
const STRANGE: f64 = 1.0;

/// Answers the operations of this part, or nothing when `op` is not one of them.
pub fn call(engine: &mut Engine, op: &str, params: &Value, _data: &[u8]) -> Option<Result<Value, String>> {
    match op {
        "together" => Some(study(engine, params)),
        "thirty" => Some(Ok(json!(thirty().into_iter().map(|(name, text)| json!({ "name": name, "text": text })).collect::<Vec<_>>()))),
        _ => None,
    }
}

// Small sums ------------------------------------------------------------

pub(crate) fn middle(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let k = v.len() / 2;
    let upper = *v.select_nth_unstable_by(k, f64::total_cmp).1;
    if v.len() % 2 == 1 { upper } else { (upper + v[..k].iter().copied().fold(f64::MIN, f64::max)) / 2.0 }
}

/// Standard deviation from the median distance to the middle. A few values make that come out too
/// small on average, which the factors for up to nine of them put right (Croux and Rousseeuw 1992).
fn scatter(v: &[f64], mid: f64) -> f64 {
    let n = v.len();
    let small = match n { 0 | 1 => return 0.0, 2 => 1.196, 3 => 1.495, 4 => 1.363, 5 => 1.206, 6 => 1.200, 7 => 1.140, 8 => 1.129, 9 => 1.107, _ => n as f64 / (n as f64 - 0.8) };
    1.4826 * small * middle(&mut v.iter().map(|x| (x - mid).abs()).collect::<Vec<_>>())
}

/// Likeness of two traces: 1 when one is a multiple of the other. Points missing in either are left out.
pub fn cosine(x: &[f64], y: &[f64]) -> Option<f64> {
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for (a, b) in x.iter().zip(y).filter(|(a, b)| a.is_finite() && b.is_finite()) {
        xy += a * b;
        xx += a * a;
        yy += b * b;
    }
    let d = (xx * yy).sqrt();
    (d > 0.0 && d.is_finite()).then(|| xy / d)
}

/// The same after each trace's own mean is taken off.
pub fn correlation(x: &[f64], y: &[f64]) -> Option<f64> {
    let (a, b): (Vec<f64>, Vec<f64>) = x.iter().zip(y).filter(|(a, b)| a.is_finite() && b.is_finite()).map(|(a, b)| (*a, *b)).unzip();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let (ma, mb) = (mean(&a), mean(&b));
    cosine(&a.iter().map(|v| v - ma).collect::<Vec<_>>(), &b.iter().map(|v| v - mb).collect::<Vec<_>>())
}

/// Everything wider than `half` points on either side: the lowest of each point and the middle
/// between its neighbours, from far to near (SNIP, Ryan 1988).
pub(crate) fn ground(y: &[f64], half: usize) -> Vec<f64> {
    let (mut b, n) = (y.to_vec(), y.len());
    let mut next = b.clone();
    for p in (1..=half.min(n.saturating_sub(1) / 2)).rev() {
        for i in p..n - p {
            next[i] = b[i].min((b[i - p] + b[i + p]) / 2.0);
        }
        b[p..n - p].copy_from_slice(&next[p..n - p]);
    }
    b
}

/// The highest value within `half` points on either side of every point.
fn widened(v: &[f64], half: usize) -> Vec<f64> {
    let mut line = std::collections::VecDeque::<usize>::new();
    let mut out = Vec::with_capacity(v.len());
    for i in 0..v.len() + half {
        if i < v.len() {
            while line.back().is_some_and(|k| v[*k] <= v[i]) {
                line.pop_back();
            }
            line.push_back(i);
        }
        if i >= half {
            while line.front().is_some_and(|k| k + half < i - half) {
                line.pop_front();
            }
            out.push(line.front().map_or(0.0, |k| v[*k]));
        }
    }
    out
}

/// Fourier transform in place. The length is a power of two.
fn fourier(v: &mut [(f32, f32)], turn: &[(f32, f32)]) {
    let n = v.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            v.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        let every = n / (2 * half);
        for block in v.chunks_exact_mut(2 * half) {
            let (low, high) = block.split_at_mut(half);
            for (k, (a, b)) in low.iter_mut().zip(high).enumerate() {
                let w = turn[k * every];
                let t = (b.0 * w.0 - b.1 * w.1, b.0 * w.1 + b.1 * w.0);
                *b = (a.0 - t.0, a.1 - t.1);
                *a = (a.0 + t.0, a.1 + t.1);
            }
        }
        half *= 2;
    }
}

// Lining up -------------------------------------------------------------

/// From a run's own time to the common one: `at + by * time`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Move {
    pub(crate) at: f64,
    pub(crate) by: f64,
}

impl Move {
    pub(crate) const NONE: Move = Move { at: 0.0, by: 1.0 };
    pub(crate) fn go(self, t: f64) -> f64 {
        self.at + self.by * t
    }
    pub(crate) fn back(self, t: f64) -> f64 {
        (t - self.at) / self.by
    }
    /// First `self`, then `next`.
    fn then(self, next: Move) -> Move {
        Move { at: next.at + next.by * self.at, by: next.by * self.by }
    }
}

/// The mean of a trace around every point of an even grid, so nothing narrow falls between two.
/// Points where the run has nothing are not numbers.
pub(crate) fn sample(s: &Signal, m: Move, low: f64, step: f64, n: usize) -> Vec<f64> {
    let count = s.values.len();
    let mut sum = Vec::with_capacity(count);
    let mut total = 0.0;
    for i in 0..count {
        if i > 0 {
            total += (s.values[i - 1] + s.values[i]) / 2.0;
        }
        sum.push(total);
    }
    let last = count as f64 - 1.0;
    // The area under straight lines between the points, up to a place counted in points.
    let up_to = |x: f64| {
        let i = (x as usize).min(count - 2);
        let f = x - i as f64;
        sum[i] + s.values[i] * f + (s.values[i + 1] - s.values[i]) * f * f / 2.0
    };
    (0..n)
        .map(|k| {
            let place = |t: f64| (m.back(low + t * step) - s.start_min) / s.step_min;
            let (a, b) = (place(k as f64 - 0.5).max(0.0), place(k as f64 + 0.5).min(last));
            if !(b - a > 1e-9) { f64::NAN } else { (up_to(b) - up_to(a)) / (b - a) }
        })
        .collect()
}

/// One run on its way through the comparison.
struct Lane<'a> {
    id: u32,
    name: String,
    role: &'a str,
    reference: bool,
    signal: &'a Signal,
    peaks: Vec<Peak>,
    noise: f64,
    /// Which run it was lined up through, and how alike the two are.
    partner: Option<usize>,
    alike: f64,
    mirrored: f64,
    lined: bool,
    to: Move,
}

/// How alike two runs are at best when one slides over the other, how far it slid, and the same for
/// the mirror image, which cannot really match.
#[derive(Clone, Copy, Default)]
struct Pair {
    a: usize,
    b: usize,
    alike: f64,
    /// Minutes to add to the times of `b`.
    slide: f64,
    mirrored: f64,
}

fn pairs(traces: &[Vec<f64>], step: f64, reach: f64) -> Vec<Pair> {
    let n = traces.first().map_or(0, Vec::len);
    let size = (2 * n).next_power_of_two();
    let turn: Vec<(f32, f32)> = (0..size / 2).map(|k| { let w = -std::f64::consts::TAU * k as f64 / size as f64; (libm::cos(w) as f32, libm::sin(w) as f32) }).collect();
    // Each trace has length one, so a product is a cosine.
    let waves: Vec<Option<Vec<(f32, f32)>>> = side_by_side(traces, |y| {
        let long = y.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !(long > 0.0) || !long.is_finite() {
            return None;
        }
        let mut v: Vec<(f32, f32)> = y.iter().map(|x| ((x / long) as f32, 0.0)).collect();
        v.resize(size, (0.0, 0.0));
        fourier(&mut v, &turn);
        Some(v)
    });
    let most = ((reach / step).ceil() as usize).clamp(1, n.saturating_sub(2).max(1));
    let near = if traces.len() <= PAIRS { traces.len() } else { PAIRS / 2 };
    let rows: Vec<usize> = (0..traces.len()).collect();
    side_by_side(&rows, |&i| {
        let mut out = vec![];
        let mut z = vec![(0f32, 0f32); size];
        for j in i + 1..traces.len().min(i + 1 + near) {
            let mut pair = Pair { a: i, b: j, ..Pair::default() };
            if let (Some(x), Some(y)) = (&waves[i], &waves[j]) {
                // The run itself goes into the real half and its mirror image into the imaginary one.
                for ((z, x), y) in z.iter_mut().zip(x).zip(y) {
                    let same = (x.0 * y.0 + x.1 * y.1, x.1 * y.0 - x.0 * y.1);
                    let turned = (x.0 * y.0 - x.1 * y.1, x.0 * y.1 + x.1 * y.0);
                    // Conjugate going in, so that the forward transform serves as the backward one.
                    *z = (same.0 - turned.1, -(same.1 + turned.0));
                }
                fourier(&mut z, &turn);
                let at = |k: isize| z[k.rem_euclid(size as isize) as usize].0 as f64 / size as f64;
                let (mut best, mut top) = (0isize, f64::MIN);
                for k in -(most as isize)..=most as isize {
                    if at(k) > top {
                        (best, top) = (k, at(k));
                    }
                    pair.mirrored = pair.mirrored.max(-z[(n as isize - 1 + k) as usize].1 as f64 / size as f64);
                }
                // Between two steps, where a parabola through the best three has its top.
                let (l, r) = (at(best - 1), at(best + 1));
                let bend = l - 2.0 * top + r;
                let part = if bend < 0.0 { ((l - r) / (2.0 * bend)).clamp(-0.5, 0.5) } else { 0.0 };
                (pair.alike, pair.slide) = (top.min(1.0), (best as f64 + part) * step);
            }
            out.push(pair);
        }
        out
    })
    .into_iter()
    .flatten()
    .collect()
}

/// Pairs peaks of two lists, in order and one to one, so that the sum of the scores is largest. A
/// score falls with the distance in time and, gently, with the ratio of the heights.
pub fn match_peaks(x: &[(f64, f64)], y: &[(f64, f64)], tolerance: f64) -> Vec<(usize, usize)> {
    let (n, m) = (x.len(), y.len());
    if n == 0 || m == 0 || !(tolerance > 0.0) {
        return vec![];
    }
    // Only pairs within the tolerance can score, so each row keeps the short stretch around it.
    let width = m + 1;
    let mut above = vec![0f64; width];
    let mut from: Vec<(usize, Vec<u8>)> = Vec::with_capacity(n);
    let mut row = above.clone();
    let mut start = 0;
    let mut filled = 0;
    for a in x {
        while start < m && y[start].0 < a.0 - tolerance {
            start += 1;
        }
        let mut end = start;
        while end < m && y[end].0 <= a.0 + tolerance {
            end += 1;
        }
        // Left of the stretch nothing changes, right of it the best so far carries on.
        for j in filled + 1..=end {
            above[j] = above[filled.min(j - 1)].max(above[j]);
        }
        filled = filled.max(end);
        row[start] = above[start];
        let mut marks = Vec::with_capacity(end - start);
        for j in start + 1..=end {
            let b = y[j - 1];
            let far = (a.0 - b.0) / tolerance;
            let ratio = a.1.abs() / b.1.abs();
            let ratio = if ratio.is_finite() && ratio > 0.0 { ratio.min(1.0 / ratio) } else { 0.0 };
            let score = above[j - 1] + libm::exp(-2.0 * far * far) * libm::pow(ratio, 0.25);
            let (up, left) = (above[j], row[j - 1]);
            let (best, mark) = if score > up && score > left { (score, 1) } else if up >= left { (up, 2) } else { (left, 3) };
            row[j] = best;
            marks.push(mark);
        }
        above[start..=end].copy_from_slice(&row[start..=end]);
        from.push((start, marks));
    }
    let mut out = vec![];
    let mut j = m;
    for i in (0..n).rev() {
        let (start, marks) = &from[i];
        j = j.min(start + marks.len());
        while j > *start {
            match marks[j - start - 1] {
                1 => { out.push((i, j - 1)); j -= 1; break; }
                2 => break,
                _ => j -= 1,
            }
        }
    }
    out.reverse();
    out
}

/// One move, and an even stretch where the pairs clearly ask for it, that takes the first of each
/// pair to the second.
fn line(pairs: &[(f64, f64)], span: f64, tolerance: f64, stretch: bool) -> Option<Move> {
    if pairs.is_empty() {
        return None;
    }
    let still = Move { at: middle(&mut pairs.iter().map(|(x, y)| y - x).collect::<Vec<_>>()), by: 1.0 };
    let left = |m: Move| middle(&mut pairs.iter().map(|(x, y)| (m.go(*x) - y).abs()).collect::<Vec<_>>());
    let (low, high) = pairs.iter().fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p.0), r.1.max(p.0)));
    if !stretch || pairs.len() < 5 || high - low < 0.25 * span {
        return Some(still);
    }
    let mut slopes = vec![];
    for (i, a) in pairs.iter().enumerate() {
        slopes.extend(pairs[i + 1..].iter().filter(|b| (b.0 - a.0).abs() > 0.1 * span).map(|b| (b.1 - a.1) / (b.0 - a.0)));
    }
    if slopes.is_empty() {
        return Some(still);
    }
    let by = middle(&mut slopes);
    let bent = Move { at: middle(&mut pairs.iter().map(|(x, y)| y - by * x).collect::<Vec<_>>()), by };
    let worth = (by - 1.0).abs() <= STRETCH && left(bent) < 0.6 * left(still) && (by - 1.0).abs() * (high - low) > 0.1 * tolerance;
    Some(if worth { bent } else { still })
}

/// The tallest peaks of a run, in time order, as time and height.
fn tall(peaks: &[Peak], m: Move, low: f64, high: f64, count: usize) -> Vec<(f64, f64, f64)> {
    let mut v: Vec<(f64, f64, f64)> = peaks.iter().filter(|p| p.area > 0.0 && p.height > 0.0).map(|p| (m.go(p.retention_min), p.height, p.retention_min)).filter(|p| (low..=high).contains(&p.0)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(count);
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

fn two(v: &[(f64, f64, f64)]) -> Vec<(f64, f64)> {
    v.iter().map(|p| (p.0, p.1)).collect()
}

/// Finds a place for every run on one time axis. Each is joined to the run most like it, so nobody
/// has to resemble a reference that was injected weeks earlier.
fn line_up(lanes: &mut [Lane], list: &[Pair], low: f64, high: f64, tolerance: f64, stretch: bool) {
    let n = lanes.len();
    for p in list {
        for (i, j) in [(p.a, p.b), (p.b, p.a)] {
            if p.alike > lanes[i].alike {
                (lanes[i].alike, lanes[i].partner) = (p.alike, Some(j));
            }
            lanes[i].mirrored = lanes[i].mirrored.max(p.mirrored);
        }
    }
    let fit: Vec<bool> = lanes.iter().map(|l| l.alike >= ALIKE && (l.alike > l.mirrored || l.alike >= SURE)).collect();
    // A run that lost its largest peak resembles nothing much. When every peak it still has stands
    // where a sound run has one, it belongs there all the same, and what it lost can be named.
    let short = |p: &Pair| {
        let (few, full, slide) = if fit[p.b] { (p.a, p.b, -p.slide) } else { (p.b, p.a, p.slide) };
        if fit[p.a] == fit[p.b] || lanes[p.a].signal.axis != lanes[p.b].signal.axis {
            return false;
        }
        let span = high - low;
        let (x, y) = (tall(&lanes[few].peaks, Move { at: slide, by: 1.0 }, low - span, high + span, 30), tall(&lanes[full].peaks, Move::NONE, low - span, high + span, 30));
        let met = match_peaks(&two(&x), &two(&y), tolerance).len();
        met >= if slide.abs() <= tolerance { 2 } else { 3 } && met == x.len() && 2 * met >= y.len()
    };
    let mut edges: Vec<&Pair> = list.iter().filter(|p| p.alike >= ALIKE && fit[p.a] && fit[p.b]).collect();
    edges.sort_by(|a, b| b.alike.total_cmp(&a.alike).then(a.a.cmp(&b.a)).then(a.b.cmp(&b.b)));
    // The tree of the most alike pairs.
    let mut group: Vec<usize> = (0..n).collect();
    fn head(g: &mut [usize], mut i: usize) -> usize {
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    let mut links: Vec<Vec<(usize, f64)>> = vec![vec![]; n];
    for p in edges {
        let (a, b) = (head(&mut group, p.a), head(&mut group, p.b));
        if a != b {
            group[a] = b;
            links[p.a].push((p.b, p.slide));
            links[p.b].push((p.a, -p.slide));
        }
    }
    // Runs that no chain of likeness connects cannot share a time axis. The part with the most
    // reference runs is the one that counts.
    let mut size: HashMap<usize, (usize, usize)> = HashMap::new();
    let heads: Vec<usize> = (0..n).map(|i| head(&mut group, i)).collect();
    for i in 0..n {
        let s = size.entry(heads[i]).or_default();
        s.0 += usize::from(lanes[i].reference);
        s.1 += 1;
    }
    let Some(main) = size.iter().filter(|(_, s)| s.1 > 1).max_by_key(|(h, s)| (**s, std::cmp::Reverse(**h))).map(|(h, _)| *h) else { return };
    // The odd one out only joins what most of the reference runs already agree on.
    let mut inside: Vec<bool> = heads.iter().map(|h| *h == main).collect();
    if 2 * size[&main].0 > lanes.iter().filter(|l| l.reference).count() {
        let mut late: Vec<&Pair> = list.iter().filter(|p| inside[p.a] != inside[p.b] && short(p)).collect();
        late.sort_by(|a, b| b.alike.total_cmp(&a.alike).then(a.a.cmp(&b.a)).then(a.b.cmp(&b.b)));
        for p in late {
            if inside[p.a] != inside[p.b] {
                (inside[p.a], inside[p.b]) = (true, true);
                links[p.a].push((p.b, p.slide));
                links[p.b].push((p.a, -p.slide));
            }
        }
    }
    let mut means = vec![(0.0, 0usize); n];
    for p in list.iter().filter(|p| inside[p.a] && inside[p.b]) {
        for i in [p.a, p.b] {
            means[i].0 += p.alike;
            means[i].1 += 1;
        }
    }
    let root = (0..n).filter(|i| heads[*i] == main).max_by(|a, b| (means[*a].0 / means[*a].1.max(1) as f64).total_cmp(&(means[*b].0 / means[*b].1.max(1) as f64)).then(b.cmp(a))).unwrap_or(0);
    let span = high - low;
    let mut wait = vec![root];
    lanes[root].lined = true;
    while let Some(i) = wait.pop() {
        for &(j, slide) in &links[i] {
            if lanes[j].lined {
                continue;
            }
            // `slide` takes j onto i. Peaks they share make it exact.
            let first = Move { at: slide, by: 1.0 };
            let (x, y) = (tall(&lanes[j].peaks, first, low - span, high + span, 30), tall(&lanes[i].peaks, Move::NONE, low - span, high + span, 30));
            let shared: Vec<(f64, f64)> = match_peaks(&two(&x), &two(&y), 1.5 * tolerance).into_iter().map(|(a, b)| (x[a].2, y[b].0)).collect();
            let step = if shared.len() >= 3 { line(&shared, span, tolerance, stretch).unwrap_or(first) } else { first };
            lanes[j].to = step.then(lanes[i].to);
            lanes[j].lined = true;
            wait.push(j);
        }
    }
    // Then every run against what all of them have in common.
    for _ in 0..3 {
        settle(lanes);
        let table = table(lanes, low, high, tolerance);
        let enough = lanes.iter().filter(|l| l.lined).count().div_ceil(2).max(2);
        let mut shared: Vec<&Column> = table.iter().filter(|c| c.found >= enough).collect();
        shared.sort_by(|a, b| b.height.total_cmp(&a.height));
        shared.truncate(40);
        for (i, l) in lanes.iter_mut().enumerate().filter(|(_, l)| l.lined) {
            let own: Vec<(f64, f64)> = shared.iter().filter_map(|c| c.cells[i].map(|k| (l.peaks[k.0].retention_min, c.at))).collect();
            if own.len() >= 3 {
                l.to = line(&own, span, tolerance, stretch).unwrap_or(l.to);
            }
        }
    }
    settle(lanes);
}

/// How large a run is against the usual, from the ratios of its peaks, and whether most of them say
/// the same. One peak of two that grew does not make a larger injection: then the size most peaks
/// share counts, or the one nearest to the usual.
fn common_size(ratios: &mut [f64]) -> (f64, bool) {
    let near = |r: f64, all: &[f64]| all.iter().filter(|x| (**x / r).ln().abs() < 0.2).count();
    let half = middle(ratios).max(1e-6);
    if 2 * near(half, ratios) > ratios.len() {
        return (half, true);
    }
    if ratios.len() >= FEW {
        return (half, false);
    }
    let best = ratios.iter().copied().filter(|r| *r > 0.0).max_by(|a, b| near(*a, ratios).cmp(&near(*b, ratios)).then(b.ln().abs().total_cmp(&a.ln().abs())));
    (best.unwrap_or(half), false)
}

/// Puts the middle reference run at no move at all, so runs read as early or late and not as "since run 1".
fn settle(lanes: &mut [Lane]) {
    let mut some: Vec<Move> = lanes.iter().filter(|l| l.lined && l.reference).map(|l| l.to).collect();
    if some.is_empty() {
        some = lanes.iter().filter(|l| l.lined).map(|l| l.to).collect();
    }
    if some.is_empty() {
        return;
    }
    let by = middle(&mut some.iter().map(|m| m.by).collect::<Vec<_>>());
    let at = middle(&mut some.iter().map(|m| m.at).collect::<Vec<_>>());
    for l in lanes.iter_mut().filter(|l| l.lined) {
        l.to = Move { at: (l.to.at - at) / by, by: l.to.by / by };
    }
}

// The table of peaks ----------------------------------------------------

/// One peak through all runs.
struct Column {
    at: f64,
    height: f64,
    found: usize,
    /// For each run, which of its peaks this is, and whether another lies as near.
    cells: Vec<Option<(usize, bool)>>,
}

/// Finds the same peak in every run without a name: peaks crowd around the same lined-up times.
fn table(lanes: &[Lane], low: f64, high: f64, tolerance: f64) -> Vec<Column> {
    // For every lined-up run its peaks, as lined-up time, height and place in its own list.
    let mut left: Vec<Vec<(f64, f64, usize)>> = lanes.iter().map(|l| {
        let mut v: Vec<(f64, f64, usize)> = l.peaks.iter().enumerate().filter(|(_, p)| l.lined && p.area > 0.0 && p.height > 0.0).map(|(k, p)| (l.to.go(p.retention_min), p.height, k)).filter(|p| (low..=high).contains(&p.0)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    }).collect();
    let mut out: Vec<Column> = vec![];
    // Peaks that found no place wait for the next round, where they may stand for a peak of their own.
    for _ in 0..8 {
        let mut all: Vec<f64> = left.iter().flatten().map(|p| p.0).collect();
        if all.is_empty() {
            break;
        }
        all.sort_by(f64::total_cmp);
        // How many peaks lie around each, counted less the farther they are.
        let wide = tolerance / 2.5;
        let mut start = 0;
        let crowd: Vec<f64> = all.iter().map(|t| {
            while all[start] < t - 3.0 * wide {
                start += 1;
            }
            all[start..].iter().take_while(|u| **u <= t + 3.0 * wide).map(|u| libm::exp(-0.5 * ((u - t) / wide).powi(2))).sum()
        }).collect();
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by(|a, b| crowd[*b].total_cmp(&crowd[*a]).then(a.cmp(b)));
        let mut at = std::collections::BTreeSet::<u64>::new();
        // Times above zero sort the same as their bits do. `low` moves them there.
        let key = |t: f64| (t - low).max(0.0).to_bits();
        for i in order {
            let t = all[i];
            if at.range(key(t - tolerance)..=key(t + tolerance)).next().is_none() {
                at.insert(key(t));
            }
        }
        let mut centres: Vec<(f64, f64)> = at.into_iter().map(|b| (f64::from_bits(b) + low, 0.0)).collect();
        // Twice: the second time the usual height helps to choose between two that are near.
        let mut cells: Vec<Vec<Option<(usize, bool)>>> = vec![];
        for turn in 0..2 {
            cells = vec![vec![None; lanes.len()]; centres.len()];
            let mut heights: Vec<Vec<f64>> = vec![vec![]; centres.len()];
            let mut times = heights.clone();
            for (r, own) in left.iter().enumerate() {
                let plain: Vec<(f64, f64)> = own.iter().map(|p| (p.0, if turn == 0 { 1.0 } else { p.1 })).collect();
                let there: Vec<(f64, f64)> = centres.iter().map(|c| (c.0, if turn == 0 { 1.0 } else { c.1 })).collect();
                for (i, j) in match_peaks(&plain, &there, tolerance) {
                    let near = |k: Option<usize>| k.and_then(|k| own.get(k)).is_some_and(|p| (p.0 - centres[j].0).abs() <= tolerance);
                    cells[j][r] = Some((own[i].2, near(i.checked_sub(1)) || near(Some(i + 1))));
                    heights[j].push(own[i].1);
                    times[j].push(own[i].0);
                }
            }
            for (j, c) in centres.iter_mut().enumerate() {
                if !times[j].is_empty() {
                    *c = (middle(&mut times[j]), middle(&mut heights[j]));
                }
            }
        }
        for (c, cells) in centres.into_iter().zip(cells) {
            let found = cells.iter().flatten().count();
            if found > 0 {
                out.push(Column { at: c.0, height: c.1, found, cells });
            }
        }
        for (r, own) in left.iter_mut().enumerate() {
            let used: std::collections::HashSet<usize> = out.iter().filter_map(|c| c.cells[r].map(|k| k.0)).collect();
            own.retain(|p| !used.contains(&p.2));
        }
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

// What is usual ---------------------------------------------------------

/// What the reference runs do at every moment, and how far from it is still usual.
struct Usual {
    line: Vec<f64>,
    width: Vec<f64>,
    /// The ground under the peaks of that line.
    low: Vec<f64>,
}

struct Seen {
    /// The trace on the common grid, and without its slow ground.
    y: Vec<f64>,
    clean: Vec<f64>,
    size: f64,
    /// Whether most of its peaks share that size.
    alike: bool,
    level: f64,
    /// By how much every moment lies outside the band, 0 where it does not.
    off: Vec<f64>,
}

impl Seen {
    fn sized(&self, low: f64, k: usize, size: f64) -> f64 {
        low + (self.y[k] - self.level - low) / size
    }
}

fn usual(seen: &[&Seen], noise: f64, half: usize, wide: usize) -> Usual {
    let n = seen.first().map_or(0, |s| s.y.len());
    let across = |f: &dyn Fn(&Seen, usize) -> f64, with: &dyn Fn(&mut Vec<f64>, usize) -> f64| -> Vec<f64> {
        let mut v = vec![];
        (0..n).map(|k| {
            v.clear();
            v.extend(seen.iter().map(|s| f(s, k)).filter(|x| x.is_finite()));
            if v.is_empty() { f64::NAN } else { with(&mut v, k) }
        }).collect()
    };
    let plain = across(&|s, k| s.y[k] - s.level, &|v, _| middle(v));
    let low = ground(&filled(&plain), wide);
    let line = across(&|s, k| s.sized(low[k], k, s.size), &|v, _| middle(v));
    let away = across(&|s, k| s.sized(low[k], k, s.size), &|v, k| scatter(v, line[k]));
    let width = widened(&filled(&away), half).iter().zip(&line).zip(&low).map(|((s, l), g)| SPREAD * s + NOISE * noise + PART * (l - g).abs()).collect();
    Usual { line, width, low }
}

/// The same with every missing point as high as the one before it.
pub(crate) fn filled(v: &[f64]) -> Vec<f64> {
    let mut last = v.iter().copied().find(|x| x.is_finite()).unwrap_or(0.0);
    v.iter().map(|x| { if x.is_finite() { last = *x; } last }).collect()
}

/// A stretch where one run leaves the band.
struct Mark {
    from: usize,
    to: usize,
    top: usize,
    /// The part outside the band, summed over its points.
    sum: f64,
    up: bool,
}

fn marks(off: &[f64], gap: usize) -> Vec<Mark> {
    let mut out: Vec<Mark> = vec![];
    for (i, v) in off.iter().enumerate().filter(|(_, v)| v.is_finite() && **v != 0.0) {
        match out.last_mut().filter(|m| m.up == (*v > 0.0) && i - m.to <= gap) {
            Some(m) => {
                m.to = i;
                m.sum += v.abs();
                if v.abs() > off[m.top].abs() {
                    m.top = i;
                }
            }
            None => out.push(Mark { from: i, to: i, top: i, sum: v.abs(), up: *v > 0.0 }),
        }
    }
    out
}

// Drift -----------------------------------------------------------------

/// The middle of the slopes between all pairs of values (Theil and Sen), and how likely chance alone
/// is to order the values this much (Mann and Kendall, two sided, normal approximation).
pub fn drift(v: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = v.len();
    if n < 3 {
        return None;
    }
    let mut slopes = Vec::with_capacity(n * (n - 1) / 2);
    let mut order = 0i64;
    for (i, a) in v.iter().enumerate() {
        for b in &v[i + 1..] {
            if b.0 != a.0 {
                slopes.push((b.1 - a.1) / (b.0 - a.0));
                order += match (b.1 - a.1).partial_cmp(&0.0) { Some(std::cmp::Ordering::Greater) => 1, Some(std::cmp::Ordering::Less) => -1, _ => 0 };
            }
        }
    }
    if slopes.is_empty() {
        return None;
    }
    let mut same: Vec<f64> = v.iter().map(|p| p.1).collect();
    same.sort_by(f64::total_cmp);
    let part = |t: f64| t * (t - 1.0) * (2.0 * t + 5.0);
    let ties: f64 = same.chunk_by(|a, b| a == b).map(|c| part(c.len() as f64)).sum();
    let var = (part(n as f64) - ties) / 18.0;
    let z = if var > 0.0 { (order.abs() - 1).max(0) as f64 / var.sqrt() } else { 0.0 };
    Some((middle(&mut slopes), libm::erfc(z / std::f64::consts::SQRT_2)))
}

// The study -------------------------------------------------------------

fn minus(v: f64, places: usize) -> String {
    format!("{v:.places$}")
}

/// "6.40 min", or whatever the runs are measured along.
fn clock(t: f64, along: &str) -> String {
    format!("{t:.2} {along}")
}

fn study(engine: &Engine, params: &Value) -> Result<Value, String> {
    let batch: Batch = serde_json::from_value(json!({ "method": params.get("method").cloned().unwrap_or(json!({})), "runs": params["runs"] })).map_err(|e| e.to_string())?;
    let mut method = batch.method.clone();
    // Names, curves and limits have no say here.
    method.compounds.clear();
    method.calibration = Default::default();
    let (from, to) = (method.integration.from_min, method.integration.to_min);
    // Without compounds, amounts and curves name nothing any more, which is no fault here.
    let batch = Batch { method, runs: batch.runs, saved: true };
    if batch.runs.len() < 2 {
        return Err("Comparing takes at least two runs".into());
    }
    if batch.runs.len() > MOST {
        return Err(format!("{} runs are too many to compare at once. {MOST} is the most", batch.runs.len()));
    }
    let stretch = params["stretch"].as_bool().unwrap_or(true);
    let chosen: Option<Vec<u32>> = params["reference"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64().map(|v| v as u32)).collect());
    if let Some(id) = chosen.iter().flatten().find(|id| !batch.runs.iter().any(|r| r.id == **id)) {
        return Err(format!("run {id} is asked for as a reference, but it is not among the runs"));
    }
    let done = engine.peaks_of(&batch)?;
    let mut lanes: Vec<Lane> = vec![];
    for (item, (name, role, signal, peaks)) in batch.runs.iter().zip(done) {
        let reference = match &chosen { Some(list) => list.contains(&item.id), None => role == "unknown" || role == "check" };
        lanes.push(Lane { id: item.id, name, role, reference: reference && role != "blank", signal, peaks, noise: 0.0, partner: None, alike: 0.0, mirrored: 0.0, lined: false, to: Move::NONE });
    }
    // With no sample at all, the standards show what is usual.
    if chosen.is_none() && !lanes.iter().any(|l| l.reference) {
        lanes.iter_mut().for_each(|l| l.reference = l.role != "blank");
    }

    // The stretch of time that at least half of the runs have.
    // Minutes and millilitres have no point in common. The runs that count like the first standard, or
    // like the first run, are compared. It is the same choice as when the peaks were measured.
    let axis = lanes.iter().find(|l| l.role == "standard").or(lanes.first()).and_then(|l| l.signal.axis.clone());
    let along = axis.as_deref().unwrap_or("min");
    let sound = |s: &Signal| s.axis == axis && s.values.len() > 3 && s.step_min > 0.0 && s.step_min.is_finite() && s.start_min.is_finite();
    let mut starts: Vec<f64> = lanes.iter().filter(|l| sound(l.signal)).map(|l| l.signal.start_min).collect();
    let mut ends: Vec<f64> = lanes.iter().filter(|l| sound(l.signal)).map(|l| l.signal.time(l.signal.values.len() - 1)).collect();
    let mut steps: Vec<f64> = lanes.iter().filter(|l| sound(l.signal)).map(|l| l.signal.step_min).collect();
    if starts.len() < 2 {
        return Err("Comparing takes at least two runs with more than three points".into());
    }
    let (low, high) = (from.unwrap_or(f64::MIN).max(middle(&mut starts)), to.unwrap_or(f64::MAX).min(middle(&mut ends)));
    let span = high - low;
    if !(span > 0.0) || !span.is_finite() {
        return Err("The runs have no stretch of time in common".into());
    }
    let step = middle(&mut steps).max(span / (FINE - 1) as f64);
    let n = (span / step) as usize + 1;
    if n < 8 {
        return Err("The stretch of time to compare holds too few points".into());
    }
    let mut widths: Vec<f64> = lanes.iter().filter(|l| sound(l.signal)).flat_map(|l| l.peaks.iter()).filter(|p| (low..=high).contains(&p.retention_min)).filter_map(|p| p.width_half_min).filter(|w| *w > 0.0).collect();
    let width = if widths.is_empty() { span / 100.0 } else { middle(&mut widths) }.clamp(step, span / 4.0);
    let tolerance = (0.5 * width).max(1.5 * step);
    // Wide enough to leave every peak standing, in points.
    let wide = |step: f64, n: usize| ((5.0 * width / step).ceil() as usize).clamp(2, (n / 3).max(2));

    // Lining up.
    let coarse = COARSE.min(n);
    let rough = span / (coarse - 1) as f64;
    let traces = side_by_side(&lanes, |l| {
        if !sound(l.signal) || l.role == "blank" {
            return vec![0.0; coarse];
        }
        let y = filled(&sample(l.signal, Move::NONE, low, rough, coarse));
        let g = ground(&y, wide(rough, coarse));
        y.iter().zip(g).map(|(v, g)| (v - g).max(0.0)).collect()
    });
    let reach = params["reach_min"].as_f64().filter(|r| *r > 0.0 && *r < span).unwrap_or(REACH * span);
    let list = pairs(&traces, rough, reach);
    drop(traces);
    line_up(&mut lanes, &list, low, high, tolerance, stretch);

    let half = ((0.35 * width / step).round() as usize).max(1);
    let mut seen: Vec<Seen> = side_by_side(&lanes, |l| {
        let y = if sound(l.signal) { sample(l.signal, l.to, low, step, n) } else { vec![f64::NAN; n] };
        let g = ground(&filled(&y), wide(step, n));
        let clean = y.iter().zip(g).map(|(v, g)| (v - g).max(0.0)).collect();
        Seen { y, clean, size: 1.0, alike: true, level: 0.0, off: vec![0.0; n] }
    });
    for (l, s) in lanes.iter_mut().zip(&seen) {
        let y: Vec<f64> = s.y.iter().copied().filter(|v| v.is_finite()).collect();
        l.noise = noise(&y);
        if l.noise == 0.0 {
            // A detector that writes whole numbers often repeats itself. Means of several points do not.
            l.noise = noise(&y.chunks_exact(15).map(|c| c.iter().sum::<f64>() / 15.0).collect::<Vec<_>>()) * 15f64.sqrt();
        }
    }

    let columns = table(&lanes, low, high, tolerance);
    let usable: Vec<usize> = (0..lanes.len()).filter(|i| lanes[*i].reference && lanes[*i].lined).collect();
    let judged = usable.len() >= FEW;
    let common: Vec<&Column> = columns.iter().filter(|c| 2 * usable.iter().filter(|i| c.cells[**i].is_some()).count() > usable.len()).collect();
    let quiet = middle(&mut usable.iter().map(|i| lanes[*i].noise).collect::<Vec<_>>());
    // How large each run is against the usual, from the heights of the peaks most runs have.
    for (i, l) in lanes.iter().enumerate().filter(|(_, l)| l.lined) {
        let mut ratios: Vec<f64> = common.iter().filter(|c| c.height > 10.0 * quiet).filter_map(|c| {
            let own = l.peaks[c.cells[i]?.0].height;
            let all = middle(&mut usable.iter().filter_map(|r| c.cells[*r].map(|k| lanes[*r].peaks[k.0].height)).collect::<Vec<_>>());
            (all > 0.0).then_some(own / all)
        }).collect();
        if !ratios.is_empty() {
            (seen[i].size, seen[i].alike) = common_size(&mut ratios);
        }
    }
    let mut band = Usual { line: vec![f64::NAN; n], width: vec![0.0; n], low: vec![0.0; n] };
    if !usable.is_empty() {
        for _ in 0..3 {
            band = usual(&usable.iter().map(|i| &seen[*i]).collect::<Vec<_>>(), quiet, half, wide(step, n));
            for (i, s) in seen.iter_mut().enumerate().filter(|(i, _)| lanes[*i].lined) {
                let _ = i;
                // A level that is the same everywhere is the detector's zero, not the sample.
                s.level = middle(&mut (0..n).filter(|k| s.y[*k].is_finite() && band.line[*k].is_finite()).map(|k| s.y[k] - (band.low[k] + (band.line[k] - band.low[k]) * s.size)).collect::<Vec<_>>());
            }
        }
    }

    // Samples from nature differ somewhere, every one of them. The band is drawn so that the typical
    // reference run stays inside it from end to end, with room to spare.
    if judged {
        let mut far: Vec<f64> = usable.iter().map(|i| {
            let s = &seen[*i];
            (0..n).filter(|k| s.y[*k].is_finite() && band.width[*k] > 0.0).map(|k| (s.sized(band.low[k], k, s.size) - band.line[k]).abs().min((s.y[k] - s.level - band.line[k]).abs()) / band.width[k]).fold(0.0, f64::max)
        }).collect();
        let by = (ROOM * middle(&mut far)).max(1.0);
        band.width.iter_mut().for_each(|w| *w *= by);
    } else {
        // Three or four runs know little about what is usual, so only what is plain is shown.
        band.width.iter_mut().for_each(|w| *w *= 2.0);
    }

    // Outside the band. What disappears when the run is taken at its own size, or as it stands, is
    // only a matter of size: a weak injection lowers its peaks, but not the solvent front.
    let front = |i: usize| common.iter().find(|c| c.cells[i].is_some()).map_or(0, |c| (((c.at - 2.0 * width - low) / step).max(0.0) as usize).min(n));
    let offs = side_by_side(&(0..lanes.len()).collect::<Vec<_>>(), |&i| {
        let (l, s) = (&lanes[i], &seen[i]);
        if !l.lined || usable.is_empty() {
            return vec![0.0; n];
        }
        let front = front(i);
        let still = (front > 0).then(|| sample(l.signal, Move::NONE, low, step, front));
        // Noise above the usual widens the band. A weak run taken at its own size has its noise enlarged too.
        let (more, sized) = (NOISE * (l.noise - quiet).max(0.0), NOISE * (l.noise / s.size - quiet).max(0.0));
        (0..n).map(|k| {
            let past = |v: f64, more: f64| { let d = v - band.line[k]; let w = band.width[k] + more; if d.abs() > w { d - w * d.signum() } else { 0.0 } };
            let least = |a: f64, b: f64| if a * b <= 0.0 { 0.0 } else if a.abs() < b.abs() { a } else { b };
            if !s.y[k].is_finite() || !band.line[k].is_finite() {
                return 0.0;
            }
            let mut d = least(past(s.sized(band.low[k], k, s.size), sized), past(s.y[k] - s.level, more));
            // Before its first peak nothing was held back by the column, so nothing there moves with the run.
            if let Some(v) = still.as_ref().and_then(|v| v.get(k)).filter(|v| v.is_finite()) {
                d = least(d, past(v - s.level, more));
            }
            d
        }).collect::<Vec<f64>>()
    });
    seen.iter_mut().zip(offs).for_each(|(s, d)| s.off = d);

    let like = likeness(&lanes, &seen, &usable, half);
    // How much of a run may lie where no reference run has been: what the reference runs do when each
    // is held against the others, up to the outer fence of Tukey (1977).
    let strange = {
        let mut v: Vec<f64> = usable.iter().filter_map(|i| like[*i].map(|k| k.outside)).collect();
        v.sort_by(f64::total_cmp);
        let at = |q: f64| { let x = q * (v.len() - 1) as f64; let i = x as usize; v[i] + (x - i as f64) * (v[(i + 1).min(v.len() - 1)] - v[i]) };
        if judged && !v.is_empty() { Some((at(0.75) + 3.0 * (at(0.75) - at(0.25))).max(STRANGE)) } else { None }
    };

    // When each run came, in the order of the sequence.
    let mid = (low + high) / 2.0;
    let late: Vec<f64> = lanes.iter().map(|l| l.to.back(mid) - mid).collect();
    let several = |list: &[usize], f: &dyn Fn(usize) -> f64| -> Vec<(f64, f64)> { list.iter().map(|i| (*i as f64, f(*i))).collect() };
    let lined: Vec<usize> = (0..lanes.len()).filter(|i| lanes[*i].lined).collect();
    let real = |v: &[(f64, f64)], least: f64| drift(v).filter(|d| v.len() >= 8 && d.1 < 0.0033 && d.0.abs() * (v[v.len() - 1].0 - v[0].0) > least);
    let times = several(&lined, &|i| late[i]);
    let sizes = several(&usable, &|i| seen[i].size.ln());
    let noises = several(&lined.iter().copied().filter(|i| lanes[*i].noise > 0.0).collect::<Vec<_>>(), &|i| lanes[i].noise.ln());
    let trend = [real(&times, 0.1 * width), real(&sizes, 0.03), real(&noises, 0.1)];
    // Where the trend expects run i, and how far runs usually lie from it.
    let expected = |v: &[(f64, f64)], slope: f64| -> (f64, f64) {
        let at = middle(&mut v.iter().map(|p| p.1 - slope * p.0).collect::<Vec<_>>());
        (at, scatter(&v.iter().map(|p| p.1 - slope * p.0 - at).collect::<Vec<_>>(), 0.0))
    };
    let whole: f64 = (0..n).map(|k| (band.line[k] - band.low[k]).max(0.0)).filter(|v| v.is_finite()).sum();
    let top = (0..n).map(|k| band.line[k] - band.low[k]).filter(|v| v.is_finite()).fold(0.0, f64::max);

    let time_slope = trend[0].map_or(0.0, |d| d.0);
    let (time_at, time_off) = expected(&times, time_slope);
    let size_slope = trend[1].map_or(0.0, |d| d.0);
    let (size_at, size_off) = expected(&sizes, size_slope);
    // Blanks hold nothing, and standards differ on purpose. They are shown and not judged.
    let aside = |l: &Lane| l.role == "blank" || (l.role == "standard" && !l.reference);
    let mut rows = vec![];
    let mut said: Vec<(usize, String, f64)> = vec![];
    let mut apart = 0;
    for (i, l) in lanes.iter().enumerate() {
        let s = &seen[i];
        let mut notes: Vec<Value> = vec![];
        if aside(l) {
            rows.push(row(l, s, None, late[i], notes, vec![], false, None));
            continue;
        }
        if !l.lined {
            apart += 1;
            let empty = !l.peaks.iter().any(|p| p.area > 0.0 && (low..=high).contains(&p.retention_min));
            let other_axis = l.signal.axis != axis;
            let why = if other_axis { format!("It is measured in {}, and the runs it stands beside in {along}. The two have no scale in common", l.signal.axis.as_deref().unwrap_or("min")) }
                else if empty { "No peak was found in this run, so there is nothing to line up".into() }
                else if l.alike < ALIKE { format!("Even its closest match, {}, is only {:.2} alike. It takes {ALIKE:.2} to line two runs up", l.partner.map_or("none", |p| lanes[p].name.as_str()), l.alike) }
                else if l.alike <= l.mirrored && l.alike < SURE { format!("It matches the mirror image of a run as well ({:.2}) as a real one ({:.2}), so the match means nothing", l.mirrored, l.alike) }
                else { "It resembles other runs, but neither it nor they match the reference runs. If they are the ones to go by, choose them as reference".into() };
            let empty = empty && !other_axis;
            let other = !other_axis && !empty && l.alike >= ALIKE && (l.alike > l.mirrored || l.alike >= SURE);
            let text = if other_axis { "is not measured along the same axis" } else if empty { "holds no peak" } else if other { "is too unlike the reference runs to line up with them" } else { "does not line up with the others" };
            notes.push(json!({ "kind": "apart", "text": if other_axis { "Not measured along the same axis" } else if empty { "Holds no peak" } else if other { "Too unlike the reference runs to line up" } else { "Does not line up" }, "why": format!("{why}.") }));
            said.push((i, text.into(), 1e9));
            rows.push(row(l, s, None, late[i], notes, vec![], judged, None));
            continue;
        }
        let away = late[i] - time_at - time_slope * i as f64;
        if judged && away.abs() > (0.5 * width).max(6.0 * time_off).max(3.0 * step) {
            let word = if away > 0.0 { "late" } else { "early" };
            notes.push(json!({ "kind": "time", "text": format!("{} {along} {word} throughout", minus(away.abs(), 2)), "value": away, "why": format!("Every peak came {} {along} {word}{}. That points to the flow, the column or the start signal, not to the sample.", minus(away.abs(), 2), if trend[0].is_some() { " against the drift of the sequence" } else { "" }) }));
            said.push((i, format!("ran {} {along} {word}", minus(away.abs(), 2)), 1e6 * away.abs() / width));
        }
        let (own, meant) = (s.size.ln(), size_at + size_slope * i as f64);
        if judged && s.alike && (own - meant).abs() > 0.22f64.max(5.0 * size_off) {
            let percent = 100.0 * (own - meant).exp();
            notes.push(json!({ "kind": "size", "text": format!("Everything at {percent:.0}%"), "value": percent, "why": format!("Its peaks are {percent:.0}% of the usual height, in the usual proportions. Check the injection volume, the dilution and the weighing.") }));
            said.push((i, format!("has every peak at {percent:.0}% of the usual height"), 1e5 * (own - meant).abs()));
        }
        // Stretches worth a word: clear of the noise, and not a sliver of the whole.
        let least = (6.0 * l.noise.max(quiet) / s.size.min(1.0)).max(0.002 * top);
        let mut list: Vec<Mark> = marks(&s.off, (0.4 * width / step).ceil() as usize).into_iter().filter(|m| s.off[m.top].abs() > least && m.sum > 0.001 * whole).collect();
        let mut spans: Vec<Value> = vec![];
        // A hump cut up by the peaks standing on it is still one hump.
        let far = |k: f64| (k * width / step) as usize;
        let broad: Vec<(usize, usize, bool)> = list.iter().filter(|m| m.to - m.from > far(6.0)).map(|m| (m.from, m.to, m.up)).collect();
        if !broad.is_empty() {
            let part = |m: &Mark| broad.iter().any(|b| b.2 == m.up && m.from <= b.1 + far(6.0) && b.0 <= m.to + far(6.0));
            let (a, b) = list.iter().filter(|m| part(m)).fold((n, 0), |r, m| (r.0.min(m.from), r.1.max(m.to)));
            let up = broad[0].2;
            let (ta, tb) = (low + a as f64 * step, low + b as f64 * step);
            let sum: f64 = list.iter().filter(|m| part(m)).map(|m| m.sum).sum();
            notes.push(json!({ "kind": "ground", "text": format!("Baseline {} from {ta:.1} to {tb:.1} {along}", if up { "raised" } else { "lowered" }), "from_min": ta, "to_min": tb, "at_min": (ta + tb) / 2.0, "up": up,
                "why": "Something broad lies under the peaks there, so areas on it may be off. Look for carry-over, a dirty column or a disturbed detector." }));
            said.push((i, format!("has a {} baseline from {ta:.1} to {tb:.1} {along}", if up { "raised" } else { "lowered" }), 100.0 * sum / whole.max(1e-300)));
            list.retain(|m| !part(m));
        }
        list.sort_by(|a, b| b.sum.total_cmp(&a.sum));
        for m in &list {
            let t = low + m.top as f64 * step;
            let reach = 0.75 * width.max((m.to - m.from) as f64 * step);
            let near = columns.iter().filter(|c| (c.at - t).abs() <= reach).min_by(|a, b| {
                // A peak most runs have speaks first, then the nearest.
                let rare = |c: &Column| 2 * usable.iter().filter(|r| c.cells[**r].is_some()).count() <= usable.len();
                (rare(a) && !m.up).cmp(&(rare(b) && !m.up)).then((a.at - t).abs().total_cmp(&(b.at - t).abs()))
            });
            let own = near.and_then(|c| c.cells[i]).map(|k| &l.peaks[k.0]);
            let others: Vec<f64> = near.map_or(vec![], |c| (0..lanes.len()).filter(|r| *r != i && (lanes[*r].reference || lanes[*r].role == "unknown")).filter_map(|r| c.cells[r].map(|k| lanes[r].peaks[k.0].height / seen[r].size)).collect());
            let all = usable.iter().filter(|r| **r != i).count();
            let at = near.map_or(t, |c| c.at);
            let mut others_mid = others.clone();
            let usually = middle(&mut others_mid);
            let common = 2 * others.len() > all;
            let (text, long, value) = match (m.up, own) {
                (true, Some(_)) if others.is_empty() => (format!("New peak at {}", clock(at, along)), format!("has a peak at {} that no other run has", clock(at, along)), None),
                (true, Some(_)) if !common => (format!("Peak at {} that only {} other run{} {}", clock(at, along), others.len(), if others.len() == 1 { "" } else { "s" }, if others.len() == 1 { "has" } else { "have" }), format!("has a peak at {} that few others have", clock(at, along)), None),
                (_, Some(p)) if common && usually > 0.0 && (p.height / s.size > usually) == m.up => {
                    let by = p.height / s.size / usually;
                    let words = if by >= 2.0 { format!("{by:.1} times the usual") } else { format!("{:.0}% {}", 100.0 * (by - 1.0).abs(), if m.up { "larger" } else { "smaller" }) };
                    (format!("Peak at {}: {words}", clock(at, along)), if by >= 2.0 { format!("has the peak at {} at {words}", clock(at, along)) } else { format!("has the peak at {} {words}", clock(at, along)) }, Some(100.0 * by))
                }
                (false, None) if common => (format!("Peak at {} is missing", clock(at, along)), format!("misses the peak at {}", clock(at, along)), Some(0.0)),
                (up, _) => (format!("{} signal at {}", if up { "More" } else { "Less" }, clock(t, along)), format!("shows {} signal than usual at {}", if up { "more" } else { "less" }, clock(t, along)), None),
            };
            // Two marks on the two sides of one peak say the same thing.
            if spans.iter().any(|s| s["text"] == json!(text)) {
                continue;
            }
            spans.push(json!({ "text": text, "at_min": t, "from_min": low + m.from as f64 * step, "to_min": low + m.to as f64 * step, "up": m.up }));
            notes.push(json!({ "kind": "peak", "text": text, "at_min": t, "from_min": low + m.from as f64 * step, "to_min": low + m.to as f64 * step, "own_min": l.to.back(t), "up": m.up, "value": value, "why": "The rest of the run is as usual, so this is in the sample, or in how it was prepared." }));
            said.push((i, long, 100.0 * m.sum / whole.max(1e-300)));
        }
        if let (Some(k), Some(limit)) = (like[i], strange) {
            if k.outside > limit && (notes.is_empty() || k.outside >= 20.0) {
                let text = format!("{:.*}% of its signal is where no reference run has any", usize::from(k.outside < 10.0), k.outside);
                notes.insert(0, json!({ "kind": "strange", "text": text, "value": k.outside, "why": format!("Held against each other, the reference runs stay below {limit:.1}%. A run far above that may be another kind of sample.") }));
                said.push((i, format!("has {:.*}% of its signal where no reference run has any", usize::from(k.outside < 10.0), k.outside), 10.0 * k.outside));
            }
        }
        let agrees = notes.is_empty();
        rows.push(row(l, s, like[i], late[i], notes, sparse(&s.off), judged, Some(agrees)));
    }

    // The verdict, largest trouble first, each run once.
    let compared = lanes.iter().filter(|l| !aside(l)).count();
    let odd: Vec<usize> = { let mut v: Vec<usize> = said.iter().map(|s| s.0).collect(); v.dedup(); v };
    let agree = compared - odd.len();
    let blanks = lanes.iter().filter(|l| l.role == "blank").count();
    let mut worst: Vec<(f64, usize, &str)> = odd.iter().filter_map(|i| said.iter().filter(|s| s.0 == *i).max_by(|a, b| a.2.total_cmp(&b.2)).map(|s| (s.2, *i, s.1.as_str()))).collect();
    worst.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut verdict = if usable.is_empty() { "No reference run lines up with another, so there is nothing to compare with.".to_string() }
        else if !judged { format!("{} reference run{} {} too few to say what is usual. This shows where runs differ, and judges none.", usable.len(), if usable.len() == 1 { "" } else { "s" }, if usable.len() == 1 { "is" } else { "are" }) }
        else if odd.is_empty() { format!("All {compared} runs agree. No difference found.") }
        else { format!("{agree} of {compared} runs agree.") };
    if !usable.is_empty() {
        for (_, i, text) in worst.iter().take(if worst.len() == 3 { 3 } else { 2 }) {
            verdict += &format!(" {} {text}.", lanes[*i].name);
        }
        if worst.len() > 3 {
            verdict += &format!(" {} more to look at.", worst.len() - 2);
        }
    }

    let runs = lanes.len().max(2) as f64 - 1.0;
    let per = |k: usize| trend[k].map(|d| d.0);
    let mut drifts = vec![];
    if let Some(d) = per(0) {
        drifts.push(json!({ "what": "time", "per_run": d, "start": time_at, "chance": trend[0].map(|d| d.1) }));
        let s = d.abs() * 60.0;
        let amount = if axis.is_some() { format!("{:.3} {along}", d.abs()) } else if s >= 0.95 { format!("{s:.1} s") } else { format!("{s:.2} s") };
        drifts[0]["text"] = json!(format!("Peaks near {mid:.0} {along} come {amount} {} with every run, {:.2} {along} over the sequence.", if d < 0.0 { "earlier" } else { "later" }, d.abs() * runs));
    }
    for (k, what, name) in [(1, "size", "Peaks"), (2, "noise", "The noise")] {
        if let Some(d) = per(k) {
            let total = 100.0 * ((d * runs).exp() - 1.0);
            let grow = if k == 1 { if d > 0.0 { "grow" } else { "shrink" } } else if d > 0.0 { "grows" } else { "falls" };
            drifts.push(json!({ "what": what, "per_run": d, "start": if k == 1 { size_at } else { 0.0 }, "text": format!("{name} {grow} by {:.0}% over the sequence.", total.abs()), "chance": trend[k].map(|d| d.1) }));
        }
    }
    let good = lined.iter().map(|i| lanes[*i].alike).fold(f64::MAX, f64::min);
    let mut turned: Vec<f64> = lanes.iter().filter(|l| l.lined).map(|l| l.mirrored).collect();
    let digits = |v: &[f64]| -> Vec<Value> { v.iter().map(|x| if x.is_finite() { json!(brief(*x)) } else { Value::Null }).collect() };
    let mut out = json!({
        "verdict": verdict, "judged": judged, "agree": agree, "of": compared, "apart": apart, "blanks": blanks, "standards": lanes.len() - compared - blanks,
        "reference": usable.iter().map(|i| lanes[*i].id).collect::<Vec<_>>(), "reference_chosen": chosen.is_some(),
        "check": { "weakest_match": (good < f64::MAX).then_some(good), "mirror_typical": middle(&mut turned.clone()), "mirror_highest": turned.drain(..).fold(0.0, f64::max), "floor": ALIKE },
        "grid": { "start_min": low, "step_min": step, "points": n }, "outside_limit_percent": strange, "tolerance_min": tolerance, "peak_width_min": width, "reach_min": reach,
        "usual": digits(&band.line), "width": digits(&band.width), "ground": digits(&band.low),
        "runs": rows, "drift": drifts,
        "peaks": columns.iter().map(|c| json!({ "at_min": c.at, "found_in": c.found, "cells": c.cells.iter().enumerate().map(|(i, k)| k.map(|(k, near)| { let p = &lanes[i].peaks[k]; json!({ "peak": k, "retention_min": p.retention_min, "area": p.area, "height": p.height, "doubtful": near }) })).collect::<Vec<_>>() })).collect::<Vec<_>>(),
    });
    if axis.is_some() {
        out["measured_in"] = json!(axis);
    }
    Ok(out)
}

/// Six digits say all there is to see and keep the answer short.
fn brief(x: f64) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return 0.0;
    }
    let k = 10f64.powi(5 - x.abs().log10().floor() as i32);
    if k.is_finite() && k > 0.0 { (x * k).round() / k } else { x }
}

/// The stretches outside the band as [first point, [values]].
fn sparse(off: &[f64]) -> Vec<Value> {
    let mut out: Vec<(usize, Vec<f64>)> = vec![];
    for (i, v) in off.iter().enumerate().filter(|(_, v)| **v != 0.0) {
        match out.last_mut().filter(|(a, l)| a + l.len() == i) {
            Some((_, l)) => l.push(brief(*v)),
            None => out.push((i, vec![brief(*v)])),
        }
    }
    out.into_iter().map(|(a, l)| json!([a, l])).collect()
}

#[allow(clippy::too_many_arguments)]
fn row(l: &Lane, s: &Seen, like: Option<Like>, late: f64, notes: Vec<Value>, off: Vec<Value>, judged: bool, agrees: Option<bool>) -> Value {
    json!({
        "id": l.id, "name": l.name, "role": l.role, "reference": l.reference, "lined_up": l.lined, "at": l.to.at, "by": l.to.by, "late_min": if l.lined { Some(late) } else { None },
        "size_percent": if l.lined { Some(100.0 * s.size) } else { None }, "level": s.level, "noise": l.noise, "best_match": l.alike, "mirror_match": l.mirrored,
        "cosine": like.and_then(|k| k.cosine), "correlation": like.and_then(|k| k.correlation), "outside_percent": like.map(|k| k.outside),
        "agrees": if judged { agrees } else { None }, "notes": notes, "off": off,
    })
}

#[derive(Clone, Copy)]
struct Like {
    cosine: Option<f64>,
    correlation: Option<f64>,
    /// Percent of the run's area that lies outside everything any reference run shows.
    outside: f64,
}

/// Every run beside the middle of the reference runs. A reference run is left out of its own.
fn likeness(lanes: &[Lane], seen: &[Seen], usable: &[usize], half: usize) -> Vec<Option<Like>> {
    let n = seen.first().map_or(0, |s| s.y.len());
    let share = |i: usize| { let t: f64 = seen[i].clean.iter().filter(|v| v.is_finite()).sum(); if t > 0.0 { 100.0 / t } else { 0.0 } };
    let shares: Vec<f64> = (0..lanes.len()).map(share).collect();
    if usable.len() < 2 {
        return vec![None; lanes.len()];
    }
    // For every moment the reference runs in order. Taking one out of a sorted list is quick.
    let moments: Vec<usize> = (0..n).collect();
    let sorted: Vec<Vec<f32>> = side_by_side(&moments, |&k| {
        let mut v: Vec<f32> = usable.iter().map(|i| (seen[*i].clean[k] * shares[*i]) as f32).filter(|v| v.is_finite()).collect();
        v.sort_by(f32::total_cmp);
        v
    });
    let without = |v: &[f32], out: Option<f32>, k: usize| -> f64 { let skip = out.map_or(usize::MAX, |o| v.partition_point(|x| *x < o)); v.get(if k >= skip { k + 1 } else { k }).map_or(f64::NAN, |x| *x as f64) };
    side_by_side(&(0..lanes.len()).collect::<Vec<_>>(), |&i| {
        if !lanes[i].lined {
            return None;
        }
        let own: Vec<f64> = seen[i].clean.iter().map(|v| v * shares[i]).collect();
        let is_ref = usable.contains(&i);
        let (mut mid, mut lows, mut highs) = (vec![f64::NAN; n], vec![0.0; n], vec![0.0; n]);
        for (k, v) in sorted.iter().enumerate() {
            let out = (is_ref && own[k].is_finite()).then_some(own[k] as f32);
            let m = v.len() - usize::from(out.is_some());
            if m > 0 {
                mid[k] = (without(v, out, (m - 1) / 2) + without(v, out, m / 2)) / 2.0;
                (lows[k], highs[k]) = (-without(v, out, 0), without(v, out, m - 1));
            }
        }
        let (lows, highs) = (widened(&lows, half), widened(&highs, half));
        let outside = own.iter().zip(&lows).zip(&highs).filter(|((y, _), _)| y.is_finite()).map(|((y, l), h)| (y - h).max(0.0) + (-l - y).max(0.0)).sum();
        Some(Like { cosine: cosine(&own, &mid), correlation: correlation(&own, &mid), outside })
    })
}

// A sequence to try it on ------------------------------------------------

/// Thirty made-up injections of one product, as text files. Nothing here was measured. Four have a
/// fault: one ran late, one was injected short, one has a peak of its own and lacks most of another,
/// and one stands on a raised baseline. The column ages a little with every run.
pub fn thirty() -> Vec<(String, String)> {
    // Time, width and height of every peak.
    const PEAKS: [(f64, f64, f64); 13] = [(2.35, 0.047, 34.0), (3.12, 0.050, 71.0), (4.41, 0.056, 18.0), (5.06, 0.058, 122.0), (6.87, 0.066, 46.0), (7.52, 0.069, 27.0), (8.94, 0.074, 188.0), (10.31, 0.080, 58.0), (11.08, 0.083, 15.0), (12.46, 0.088, 96.0), (13.73, 0.093, 39.0), (15.20, 0.099, 64.0), (16.64, 0.105, 12.0)];
    let mut out = vec![];
    for run in 1..=30u64 {
        let mut state = run.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66;
        let mut even = || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; (state >> 11) as f64 / (1u64 << 53) as f64 };
        for _ in 0..20 { even(); }
        let mut normal = || (0..12).map(|_| even()).sum::<f64>() - 6.0;
        let late = if run == 9 { 0.24 } else { 0.0 };
        let load = if run == 17 { 0.58 } else { 1.0 + 0.02 * normal() };
        let age = 1.0 - 0.0009 * (run as f64 - 1.0);
        let turn = 0.1 * normal();
        let mut peaks: Vec<(f64, f64, f64)> = PEAKS.iter().enumerate().map(|(k, p)| (p.0 * age + late + 0.003 * normal(), p.1, p.2 * load * (1.0 + 0.035 * normal()) * if run == 24 && k == 9 { 0.22 } else { 1.0 })).collect();
        if run == 24 { peaks.push((6.18 * age, 0.063, 21.0)); }
        let mut text = String::from("Time (min),Signal (mAU)\n");
        for i in 0..=2250 {
            let t = i as f64 * 0.008;
            let bell = |c: f64, w: f64| libm::exp(-0.5 * ((t - c) / w).powi(2));
            let mut y = 0.6 + 0.07 * t + 0.2 * libm::sin(t / 5.0 + turn) + 0.07 * normal() + 4.0 * bell(1.02, 0.03) - 6.0 * bell(1.11, 0.035);
            for p in &peaks { if (t - p.0).abs() < 1.2 { y += p.2 * (bell(p.0, p.1) + 0.05 * bell(p.0 + 1.5 * p.1, 1.6 * p.1)); } }
            if run == 13 { y += 5.5 * bell(8.3, 0.95); }
            text += &format!("{t:.3},{y:.3}\n");
        }
        out.push((format!("{run:02} Tablet lot {}.csv", 700 + run), text));
    }
    out
}
