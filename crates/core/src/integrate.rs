//! Peak finding and integration: slope detection, straight baselines and
//! drop lines at valleys, or curves fitted to each merged peak.
use crate::fit::{separate, Curve, Fit};
use crate::model::Signal;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Width at half height of the narrowest peak of interest, in minutes. Measured when absent.
    pub peak_width_min: Option<f64>,
    /// How much wider peaks get with every minute, 0 where they do not. Measured when absent.
    pub widening: Option<f64>,
    /// Slope that starts a peak, in signal units per minute. Estimated from noise when absent.
    pub slope: Option<f64>,
    /// Smallest height kept, in signal units. Estimated from noise and baseline wander when absent.
    pub min_height: Option<f64>,
    /// Peaks with an apex outside this window are left out, in minutes.
    pub from_min: Option<f64>,
    pub to_min: Option<f64>,
    pub overlap: Overlap,
    /// Counts what goes below the baseline as peaks too, as with refractive index or indirect UV.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dips: bool,
}

/// What to do where peaks run into each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Overlap {
    /// Fit where a cut would misplace area and the curves describe the trace. Cut elsewhere.
    #[default]
    Auto,
    /// Cut at the lowest point between them, as most software does.
    Drop,
    /// Fit a curve to each, so every peak keeps its own tail. Falls back to the cut when the
    /// curves do not describe the trace.
    Fit,
}

/// A change made by hand. The raw trace never changes; edits replay on top of it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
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
        Settings { peak_width_min: None, widening: None, slope: None, min_height: None, from_min: None, to_min: None, overlap: Overlap::Auto, dips: false }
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
    /// How each side meets its neighbour: B for baseline, V for valley, T for the tail of a larger
    /// peak it rides on. "Fit" for a fitted curve.
    pub kind: String,
    /// Baseline level under the start and end.
    pub baseline: [f64; 2],
    /// The baseline as time and level, where it follows a bend rather than a straight line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline_curve: Option<Vec<[f64; 2]>>,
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
    /// Where that stretch lies.
    #[serde(default)]
    pub noise_span: Option<[f64; 2]>,
    pub retention_factor: Option<f64>,
    /// Height over the higher valley beside it, where it touches a neighbour.
    #[serde(default)]
    pub peak_to_valley: Option<f64>,
    /// Times where a second peak seems to hide in this one's side.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shoulders: Vec<f64>,
    pub area_percent: f64,
    /// Goes down from its baseline. Height and area are counted upwards all the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dip: bool,
    pub warnings: Vec<String>,
    /// Area of the smaller peaks that ride on this one's tail. It is not in `area`.
    #[serde(default, skip_serializing_if = "none")]
    pub riders: f64,
    /// Its shape as time and signal, where that is not the trace: a fitted curve, or the tail that
    /// runs on under smaller peaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<Vec<[f64; 2]>>,
}

fn none(v: &f64) -> bool {
    *v == 0.0
}

/// What one change by hand came to.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Done {
    /// False when nothing was there to change.
    pub changed: bool,
    /// The same in plain words.
    pub text: String,
    /// Area of the peaks it touched, before and after.
    pub area_before: f64,
    pub area_after: f64,
}

/// What the detector saw before any change by hand.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub peaks: Vec<Peak>,
    /// Everything that rises or dips out of the baseline, also what was too small or upside down
    /// to be a peak. Noise is never measured here.
    pub unquiet: Vec<(f64, f64)>,
    /// What to know about the run as a whole, in plain words.
    pub notes: Vec<String>,
    /// One line for every change by hand, in their order.
    pub done: Vec<Done>,
    /// The peak width that was used, measured or set.
    pub peak_width_min: f64,
    /// How much wider peaks get with every minute, 0 where they do not.
    pub widening: f64,
    /// How much the smoothed trace moves about where nothing is there.
    sway: f64,
    /// Height that stands clear of noise and baseline wander.
    clear: f64,
    /// Stretches far above the baseline that are in no peak: start, highest point, end and area.
    bare: Vec<[f64; 4]>,
    /// Dips that stand clear of the noise: lowest point and depth.
    dips: Vec<(f64, f64)>,
    /// The trace with its dips folded up, where they count as peaks.
    folded: Option<Vec<f64>>,
}

/// The width at half height to expect of a narrow peak. Under a constant solvent it grows with
/// time, under a solvent gradient it hardly does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widths {
    pub narrowest: f64,
    pub widening: f64,
}

impl Widths {
    fn at(&self, t: f64) -> f64 {
        self.narrowest.max(self.widening * t)
    }
}

/// Finds peaks, replays edits, then works out the measures that depend on neighbours.
pub fn analyse(sig: &Signal, set: &Settings, edits: &[Edit], void_min: Option<f64>) -> Vec<Peak> {
    complete(sig, set, find(sig, set), edits, void_min).peaks
}

/// The chosen part of a trace.
fn window(sig: &Signal, set: &Settings) -> Option<Signal> {
    let (a, b) = (set.from_min.map_or(0, |t| index(sig, t)), set.to_min.map_or(sig.values.len().saturating_sub(1), |t| index(sig, t)));
    let part = sig.values.get(a..=b).filter(|_| b > a)?;
    Some(Signal { start_min: sig.time(a), values: part.to_vec(), name: String::new(), units: sig.units.clone(), step_min: sig.step_min, axis: sig.axis.clone(), ..Signal::default() })
}

/// Readings that no detector saw: one or two points far away, while those on either side agree with
/// each other, or a short row of them that sits flat somewhere else, as when a cable drops out. A
/// peak has flanks, and even the sharpest one that can be measured at all lifts its neighbours.
/// Where there are many of them they are the nature of the data and stay.
pub fn strays(sig: &Signal) -> Vec<usize> {
    let (y, n) = (&sig.values, sig.values.len());
    if n < 20 {
        return vec![];
    }
    let mut odd: Vec<(usize, usize, f64)> = vec![];
    for i in 0..n {
        for len in [1, 2] {
            if i + len > n || odd.last().is_some_and(|o| o.0 + o.1 > i) {
                break;
            }
            let near = (i.saturating_sub(2)..(i + len + 2).min(n)).filter(|j| *j < i || *j >= i + len).map(|j| y[j]);
            let (low, high) = near.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
            let (least, most) = y[i..i + len].iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            let off = (least - high).max(low - most);
            if off > FAR * (high - low) && off > 0.0 {
                odd.push((i, len, off));
                break;
            }
        }
    }
    odd.extend(gone(y));
    // The noise takes longer to measure, and most traces never get here.
    if odd.is_empty() {
        return vec![];
    }
    let all = |odd: &[(usize, usize, f64)]| odd.iter().flat_map(|o| o.0..o.0 + o.1).collect::<Vec<_>>();
    // A reading near the largest number there is makes the noise endless.
    let floor = Some(noise(y)).filter(|v| v.is_finite()).unwrap_or(0.0).max(least_of(y, &all(&odd)));
    odd.retain(|o| o.2 > FAR * floor);
    if odd.len() > (n / 250).clamp(3, 20) {
        return vec![];
    }
    let mut out = all(&odd);
    out.sort();
    out.dedup();
    out
}

/// How many times further away than its neighbours are apart a stray reading stands.
const FAR: f64 = 12.0;

/// Short rows of readings that jump away, stay level and jump back: a signal that was not there.
fn gone(y: &[f64]) -> Vec<(usize, usize, f64)> {
    let (n, mut out, mut i) = (y.len(), vec![], 3);
    let step = |k: usize| y[k] - y[k - 1];
    while i + 6 < n {
        let away = step(i);
        // Before the jump the trace went its way in steps far smaller than it.
        if !(away.abs() > FAR * step(i - 1).abs().max(step(i - 2).abs())) {
            i += 1;
            continue;
        }
        let back = (i + 1..(i + 1 + (n / 100).min(30)).min(n - 2)).find(|&k| step(k).abs() > 0.2 * away.abs());
        match back {
            Some(k) if k - i >= 3 && step(k) * away < 0.0 && (y[k] - y[i - 1]).abs() < 0.5 * away.abs() && step(k).abs() > FAR * step(k + 1).abs().max(step(k + 2).abs())
                && (i + 1..k).all(|j| step(j).abs() * FAR < away.abs()) => {
                out.push((i, k - i, away.abs().min(step(k).abs())));
                i = k + 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// The least noise of the trace without the points in question, as one of them can be larger than all else.
fn least_of(y: &[f64], odd: &[usize]) -> f64 {
    let mut rest = y.to_vec();
    odd.iter().for_each(|&i| rest[i] = rest[if i > 0 { i - 1 } else { odd.len().min(y.len() - 1) }]);
    least_noise(&rest)
}

/// The rows of neighbours in a list of points: first and last.
fn rows(points: &[usize]) -> Vec<(usize, usize)> {
    points.chunk_by(|a, b| a + 1 == *b).map(|c| (c[0], c[c.len() - 1])).collect()
}

/// The trace with its stray points bridged. The one that was read stays as it is.
fn bridged(sig: &Signal, strays: &[usize]) -> Signal {
    let (mut out, n) = (sig.clone(), sig.values.len());
    let y = &sig.values;
    for (a, b) in rows(strays) {
        let (l, r) = (a.checked_sub(1).map(|i| y[i]), y.get(b + 1).copied());
        let (Some(l), Some(r)) = (l, r) else {
            let v = l.or(r).unwrap_or(0.0);
            out.values[a..=b].fill(v);
            continue;
        };
        // Across a longer row the curve goes on as steeply as it came, so that the top of a peak stays round.
        let wide = (b - a + 2) as f64;
        let steep = if b - a >= 2 && a >= 4 && b + 4 < n { ((y[a - 1] - y[a - 4]) / 3.0 * wide, (y[b + 4] - y[b + 1]) / 3.0 * wide) } else { (r - l, r - l) };
        for i in a..=b {
            let u = (i + 1 - a) as f64 / wide;
            let (u2, u3) = (u * u, u * u * u);
            out.values[i] = (2.0 * u3 - 3.0 * u2 + 1.0) * l + (u3 - 2.0 * u2 + u) * steep.0 + (3.0 * u2 - 2.0 * u3) * r + (u3 - u2) * steep.1;
        }
    }
    out
}

/// What was bridged, in plain words.
fn bridges(sig: &Signal, odd: &[usize]) -> Vec<String> {
    let (along, time) = (sig.along(), |i: usize| format!("{:.3}", sig.time(i)));
    let value = |i: usize| if sig.values[i].abs() < 1e9 { short(sig.values[i]) } else { format!("{:e}", sig.values[i]) };
    let (few, long): (Vec<_>, Vec<_>) = rows(odd).into_iter().partition(|(a, b)| b - a < 2);
    let mut out: Vec<String> = long.iter().map(|&(a, b)| format!("The signal jumps to {} at {} {along} and back {} readings later. No peak does that, so a curve across the gap was used instead", value(a), time(a), b - a + 1)).collect();
    if few.len() > 3 {
        let list: Vec<String> = few.iter().map(|&(a, _)| time(a)).collect();
        out.push(format!("Spikes of one or two readings at {} {along}. No peak is that narrow, so the line between their neighbours was used instead", list.join(", ")));
    } else {
        out.extend(few.iter().map(|&(a, b)| if a == b {
            format!("One reading at {} {along} is {}, far from the ones beside it. No peak is that narrow, so the line between its neighbours was used instead", time(a), value(a))
        } else {
            format!("Two readings from {} {along} are {} and {}, far from the ones beside them. No peak is that narrow, so the line between their neighbours was used instead", time(a), value(a), value(b))
        }));
    }
    out
}

/// Points kept in half a peak width, at least. More of them say nothing new about a peak.
const PLENTY: usize = 100;

/// The trace with neighbouring points averaged where a detector took far more of them than a peak of
/// this width needs. That loses nothing of the peak and evens out the noise. Without it a search among
/// millions of points meets rare readings that look like the foot of a peak, and it takes long.
fn thinned(sig: &Signal, width_min: f64) -> std::borrow::Cow<'_, Signal> {
    let every = (width_min / sig.step_min / 2.0) as usize / PLENTY;
    if every < 2 {
        return std::borrow::Cow::Borrowed(sig);
    }
    let values = sig.values.chunks_exact(every).map(|v| v.iter().sum::<f64>() / every as f64).collect();
    std::borrow::Cow::Owned(Signal { start_min: sig.start_min + (every - 1) as f64 / 2.0 * sig.step_min, step_min: every as f64 * sig.step_min, values, name: String::new(), units: sig.units.clone(), axis: sig.axis.clone(), ..Signal::default() })
}

/// The least height to look for in a thinned trace. Averaging brings out bumps that nobody can see in
/// the trace as it was recorded, and what counts as detected is judged there.
fn visible(sig: &Signal, thin: &Signal, noise: impl Fn() -> f64) -> f64 {
    if thin.values.len() < sig.values.len() { 10.0 * noise() } else { 0.0 }
}

/// The peak widths these settings lead to in this trace.
pub fn widths_for(sig: &Signal, set: &Settings) -> Widths {
    let set_by_hand = Widths { narrowest: set.peak_width_min.unwrap_or(plain_width(sig)), widening: set.widening.unwrap_or(0.0) };
    if set.peak_width_min.is_some() && set.widening.is_some() {
        return set_by_hand;
    }
    let Some(part) = window(sig, set) else { return set_by_hand };
    let seen = widths(&part);
    Widths { narrowest: set.peak_width_min.unwrap_or(seen.narrowest), widening: set.widening.unwrap_or(seen.widening) }
}

/// Finds the peaks of a run whose peaks widen. The whole run is searched with a few windows, each
/// twice as wide as the one before, and every stretch of time takes the result that suits it.
/// The results are joined where neither has a peak.
fn layers(part: &Signal, set: &Settings, w: Widths, least: f64) -> Vec<Found> {
    let last = part.time(part.values.len() - 1);
    let mut out = vec![integrate(part, set, w.narrowest, least)];
    let mut width = 2.0 * w.narrowest;
    let mut spare: Vec<Peak> = vec![];
    while width <= w.at(last) && part.values.len() >= 8 * half_window(part, width) {
        let ideal = width / 2f64.sqrt() / w.widening;
        // A wider window leaves less calm trace to learn from, but the run is as noisy as it was.
        let mut next = integrate(part, set, width, out[out.len() - 1].clear);
        let before = &out[out.len() - 1];
        let clear = |t: &f64| before.peaks.iter().chain(&next.peaks).all(|p| *t <= p.start_min || *t >= p.end_min);
        let from = before.peaks.first().map_or(part.start_min, |p| p.start_min).max(ideal / 1.5);
        let places = before.peaks.iter().chain(&next.peaks).flat_map(|p| [p.start_min, p.end_min]).chain([ideal]);
        let cut = places.filter(|t| *t >= from && *t <= 1.5 * ideal && clear(t)).min_by(|a, b| (a - ideal).abs().total_cmp(&(b - ideal).abs()));
        if let Some(cut) = cut {
            // A narrow window can miss a peak that is far wider than it. Then this one's stands.
            spare.extend(next.peaks.iter().filter(|p| p.start_min < cut && p.height > 20.0 * next.clear).cloned());
            next.peaks.retain(|p| p.start_min >= cut);
            next.unquiet.retain(|u| u.1 > cut);
            next.dips.retain(|d| d.0 >= cut);
            next.notes.retain(|n| n.starts_with("The trace is still"));
            let before = out.last_mut().unwrap();
            before.peaks.retain(|p| p.end_min <= cut);
            before.unquiet.retain(|u| u.0 < cut);
            before.dips.retain(|d| d.0 < cut);
            before.notes.retain(|n| !n.starts_with("The trace is still"));
            out.push(next);
        }
        width *= 2.0;
    }
    for p in spare {
        if out.iter().flat_map(|f| &f.peaks).all(|q| q.end_min <= p.start_min || q.start_min >= p.end_min) {
            out[0].peaks.push(p);
        }
    }
    out[0].peaks.sort_by(|a, b| a.retention_min.total_cmp(&b.retention_min));
    out
}

/// The part that depends only on the trace and the settings.
pub fn find(sig: &Signal, set: &Settings) -> Found {
    let odd = strays(sig);
    let find_in = if set.dips { |sig: &Signal, set: &Settings| fold(sig, set, None) } else { without_ghosts };
    if !odd.is_empty() {
        let mut found = find_in(&bridged(sig, &odd), set);
        // One outside the chosen window has no part in the result.
        let (from, to) = (set.from_min.map_or(0, |t| index(sig, t)), set.to_min.map_or(sig.values.len() - 1, |t| index(sig, t)));
        let odd: Vec<usize> = odd.into_iter().filter(|i| (from..=to).contains(i)).collect();
        found.notes.extend(bridges(sig, &odd));
        return found;
    }
    find_in(sig, set)
}

/// The way back up from a dip looks like the front of a peak. So where a baseline starts or ends in a
/// dip, the search goes again with the dips folded up, and leaves them out of what it finds.
fn without_ghosts(sig: &Signal, set: &Settings) -> Found {
    let found = find_in(sig, set);
    let fast = noise(&sig.values);
    let ghosts = |f: &Found| f.peaks.iter().filter(|p| in_dip(sig, p, fast)).count();
    if found.dips.is_empty() || set.slope.is_some() || ghosts(&found) == 0 || found.notes.iter().any(|n| n.starts_with("The baseline swings")) {
        return found;
    }
    let mut next = fold(sig, set, Some(half_window(sig, found.peak_width_min)));
    let turned = next.folded.take().unwrap_or_default();
    next.peaks.retain(|p| { let top = index(sig, p.retention_min); turned.get(top).is_none_or(|v| *v <= sig.values[top]) });
    // Every peak that had nothing to do with a dip has to come out of it as it was.
    let kept = |p: &Peak| next.peaks.iter().any(|q| q.retention_min > p.start_min && q.retention_min < p.end_min && (q.area / p.area - 1.0).abs() < 0.1);
    if ghosts(&next) >= ghosts(&found) || found.peaks.iter().any(|p| !in_dip(sig, p, fast) && p.height > 10.0 * found.clear.max(fast) && !kept(p)) {
        return found;
    }
    next.notes.extend(found.notes.into_iter().filter(|n| n.contains("below the baseline at")));
    next.dips = found.dips;
    next
}

/// Whether the trace on both sides of a dip lies above it for the most part, and next to nothing for a
/// long way around lies as low. A valley between two peaks on a tail looks like a dip up close, but the
/// trace beyond it is lower still, and in a crowd of peaks there are other valleys like it.
fn sunken(y: &[f64], at: usize, half: usize, depth: f64) -> bool {
    let wide = &y[at.saturating_sub(150 * half)..(at + 150 * half).min(y.len())];
    let step = (wide.len() / 2000).max(1);
    let mut around: Vec<f64> = wide.iter().step_by(step).copied().collect();
    let low = around.len() / 10;
    if *around.select_nth_unstable_by(low, f64::total_cmp).1 - y[at] < 0.25 * depth {
        return false;
    }
    let sides = [(at.saturating_sub(12 * half), at.saturating_sub(2 * half)), ((at + 2 * half).min(y.len()), (at + 12 * half).min(y.len()))];
    sides.iter().filter(|(a, b)| b - a > half).all(|&(a, b)| median(y[a..b].to_vec()) - y[at] > 0.1 * depth)
}

/// Finds dips on the trace turned upside down, folds each of them up about its own baseline, and
/// searches what comes of that. From there on a dip is a peak like any other. Where nobody asked for
/// dips to be counted, only those go that are `sunken`, by the half window given.
fn fold(sig: &Signal, set: &Settings, half: Option<usize>) -> Found {
    let up = find_in(sig, set).peaks;
    let over = Signal { values: sig.values.iter().map(|v| -v).collect(), ..sig.clone() };
    let mut values = sig.values.clone();
    let fast = noise(&sig.values);
    let mut last = 0;
    for mut d in find_in(&over, set).peaks {
        // The valley between two peaks is no dip.
        let t = d.retention_min;
        // Seen upside down, the ground of a dip runs over to the top of a peak beside it. It ends at
        // the foot of that peak.
        for p in up.iter().filter(|p| !in_dip(sig, p, fast)) {
            if p.start_min > t && p.start_min < d.end_min && p.retention_min - p.start_min > 0.0 {
                (d.end_min, d.baseline[1], d.baseline_curve) = (p.start_min, -sig.values[index(sig, p.start_min)], None);
            } else if p.end_min < t && p.end_min > d.start_min {
                (d.start_min, d.baseline[0], d.baseline_curve) = (p.end_min, -sig.values[index(sig, p.end_min)], None);
            }
        }
        if half.is_some_and(|h| !sunken(&sig.values, index(sig, t), h, d.height)) {
            continue;
        }
        let above = |p: &Peak| sig.values[index(sig, t)] > drawn(p, t) - 0.5 * d.height;
        // It has to come back up, too: on both sides where it stands alone, on one beside another dip.
        let (a, b) = (index(sig, d.start_min), index(sig, d.end_min));
        let feet = if d.kind == "BB" { sig.values[a] + (sig.values[b] - sig.values[a]) * (t - d.start_min) / (d.end_min - d.start_min) } else { sig.values[a..=b].iter().copied().fold(f64::MIN, f64::max) };
        if feet - sig.values[index(sig, t)] < 0.5 * d.height || up.iter().any(|p| t > p.start_min && t < p.end_min && d.height < p.height || t >= p.start_min && t <= p.end_min && above(p) && !in_dip(sig, p, fast)) {
            continue;
        }
        let (a, b) = (index(sig, d.start_min).max(last), index(sig, d.end_min));
        let high = |i: usize| sig.values[i] + drawn(&d, sig.time(i));
        let mut i = a;
        while i <= b {
            // A peak that stands beside the dip, above its baseline, stays the way up it is.
            let end = (i..=b).find(|k| high(*k) <= 0.0).unwrap_or(b + 1);
            let stands = end - i > 3 && (i..end).map(high).fold(0.0, f64::max) > (5.0 * fast).max(0.01 * d.height);
            for k in i..end.max(i + 1) {
                if !stands { values[k] = -2.0 * drawn(&d, sig.time(k)) - sig.values[k] }
            }
            i = end.max(i + 1);
        }
        last = last.max(b + 1);
    }
    let mut found = find_in(&Signal { values: values.clone(), ..sig.clone() }, set);
    found.folded = Some(values);
    found
}

/// Folds up the stretch under a hand baseline where the trace runs below it.
fn fold_under(sig: &mut Signal, half: usize, start_min: f64, end_min: f64) {
    let (a, b) = (index(sig, start_min.min(end_min)), index(sig, start_min.max(end_min)));
    if b < a + 3 {
        return;
    }
    let s = smooth(&sig.values, half).0;
    let line = |i: usize| s[a] + (s[b] - s[a]) * (i - a) as f64 / (b - a) as f64;
    if (a..=b).map(|i| s[i] - line(i)).sum::<f64>() < 0.0 {
        (a..=b).for_each(|i| sig.values[i] = 2.0 * line(i) - sig.values[i]);
    }
}

/// Keeps the stretches far above the baseline that no peak covers. One matters when it is as large as
/// a peak that matters. The largest one is often the solvent.
fn missed(part: &Signal, found: &mut Found) {
    let mut areas: Vec<f64> = found.peaks.iter().map(|p| p.area).collect();
    areas.sort_by(f64::total_cmp);
    let worth = 0.01 * areas.iter().rev().skip(1).sum::<f64>();
    let Found { bare, peaks, .. } = found;
    bare.retain(|b| b[3] > worth && b[0] > part.time(2) && b[2] < part.time(part.values.len() - 3) && peaks.iter().all(|p| p.end_min <= b[0] || p.start_min >= b[2]));
    bare.sort_by(|a, b| a[1].total_cmp(&b[1]));
    bare.dedup_by(|b, a| b[0] <= a[2]);
}

/// A width set too narrow does not see a peak that is far wider, or only its top, on a baseline that
/// climbs up its sides. Of the wider windows, the one that explains most of that says what is there.
/// The width a run measures for itself suits its peaks, and there a wider search finds more solvent
/// steps than peaks (scripts/hard.py steep). So this is only for a width set narrower than that.
fn widen(sig: &Signal, part: &Signal, set: &Settings, w: Widths, clear: f64, found: &mut Found) {
    let covers = |p: &Peak, t: f64| t > p.start_min && t < p.end_min;
    let clear_of = |p: &Peak, q: &Peak| q.end_min <= p.start_min || q.start_min >= p.end_min;
    let broad = |q: &Peak| q.width_half_min.is_some_and(|v| v > 10.0 * w.at(q.retention_min));
    let only_top = |p: &Peak, q: &Peak| broad(q) && covers(p, q.retention_min) && p.area > 1.05 * q.area;
    // A bump on the tail of a peak a thousand times its size does not stand in the way of it.
    let speck = |p: &Peak, q: &Peak| 1000.0 * q.height < p.height && 1000.0 * q.area < p.area;
    let mut wider: Vec<Found> = vec![];
    let mut width = 2.0 * w.at(part.time(part.values.len() - 1));
    if found.bare.is_empty() && !found.peaks.iter().any(broad) || w.narrowest > 0.9 * widths(part).narrowest {
        return;
    }
    while half_window(part, width) < 1000 && part.values.len() >= 8 * half_window(part, width) {
        wider.push(integrate(part, set, width, clear));
        width *= 2.0;
    }
    for _ in 0..4 {
        let mut best = (0.0, vec![]);
        for next in &wider {
            let gain = |p: &Peak| found.bare.iter().filter(|b| covers(p, b[1])).map(|b| b[3]).chain(found.peaks.iter().filter(|q| only_top(p, q)).map(|q| p.area - q.area)).sum::<f64>();
            let fits = |p: &&Peak| p.height > 20.0 * next.clear && gain(p) > 0.0 && found.peaks.iter().all(|q| clear_of(p, q) || speck(p, q) || only_top(p, q));
            let peaks: Vec<Peak> = next.peaks.iter().filter(fits).cloned().collect();
            let explained: f64 = peaks.iter().map(gain).sum();
            if explained > 1.1 * best.0 {
                best = (explained, peaks);
            }
        }
        if best.1.is_empty() {
            break;
        }
        let mut more = Found { peaks: best.1, peak_width_min: w.narrowest, clear, ..Found::default() };
        if set.overlap != Overlap::Drop {
            unmerge(sig, set, &mut more);
        }
        found.peaks.retain(|q| more.peaks.iter().all(|p| clear_of(p, q)));
        found.peaks.append(&mut more.peaks);
        found.peaks.sort_by(|a, b| a.retention_min.total_cmp(&b.retention_min));
        missed(part, found);
    }
}

fn find_in(sig: &Signal, set: &Settings) -> Found {
    let along = sig.along();
    // Only the chosen window is searched, so nothing outside it can bend a baseline or the noise.
    let Some(part) = window(sig, set) else { return Found::default() };
    let w = widths_for(sig, set);
    let all = part;
    let part = thinned(&all, w.narrowest);
    let least = visible(&all, &part, || noise(&all.values));
    let mut found = Found { peak_width_min: w.narrowest, widening: w.widening, ..Found::default() };
    let mut clear = 0.0f64;
    for mut layer in layers(&part, set, w, least) {
        clear = layer.clear;
        if set.overlap != Overlap::Drop {
            unmerge(sig, set, &mut layer);
        }
        found.peaks.append(&mut layer.peaks);
        found.unquiet.append(&mut layer.unquiet);
        found.notes.append(&mut layer.notes);
        found.bare.append(&mut layer.bare);
        found.dips.append(&mut layer.dips);
    }
    if set.slope.is_none() {
        // How wide a window shows the wave best depends on how wide the peaks were taken to be.
        let seen = [1.0, 0.5, 2.0].into_iter().take_while(|_| set.min_height.is_none()).find_map(|k| { let wave = slow(&part, Widths { narrowest: k * w.narrowest, ..w }); swell(&part, &wave).map(|s| (wave, s)) });
        let swings = seen.is_some();
        if let Some((wave, (every, high))) = seen {
            still(&part, set, w, &wave, &mut found);
            found.notes.push(format!("The baseline swings in a slow wave, a crest every {} {along} and {} {} high. Its crests are not counted, and each peak is measured from the wave beside it. A room that warms and cools does this", short(every), short(high), sig.units));
        }
        if set.overlap == Overlap::Auto {
            skim(&part, &mut found);
        }
        snug(&part, &mut found, swings);
    }
    missed(&part, &mut found);
    if set.peak_width_min.is_some() {
        widen(sig, &part, set, w, clear, &mut found);
    }
    let places: Vec<String> = found.bare.iter().map(|b| format!("{:.3}", b[1])).collect();
    match places.as_slice() {
        [] => (),
        [one] => found.notes.push(format!("The trace is far above its baseline at {one} {along}, but that is not in any peak. Look there, and add the peak by hand if it is one")),
        _ => found.notes.push(format!("The trace is far above its baseline at {} {along}, but none of that is in a peak. Look there, and add by hand what is a peak", listed(&places))),
    }
    // What goes down is not measured unless the method says so, and that has to be said.
    found.dips.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.dips.dedup_by(|b, a| b.0 - a.0 < w.at(b.0));
    let tall = found.peaks.iter().map(|p| p.height).fold(0.0, f64::max);
    let dips: Vec<&(f64, f64)> = found.dips.iter().filter(|d| d.1 > 0.01 * tall).collect();
    if !dips.is_empty() && !set.dips {
        let at: Vec<String> = dips.iter().map(|d| format!("{:.2}", d.0)).collect();
        let deep = short(dips.iter().map(|d| d.1).fold(0.0, f64::max));
        let (what, are) = if let [_] = dips[..] { ("A dip", format!("{deep} {} deep, is not measured. If it is a peak", sig.units)) } else { ("Dips", format!("up to {deep} {} deep, are not measured. If they are peaks", sig.units)) };
        found.notes.push(format!("{what} below the baseline at {} {along}, {are}, as with refractive index or indirect UV, turn on Count dips under Method", listed(&at)));
    }
    // Stairs without noise on them: rounded so coarsely that the smaller peaks lost their shape.
    let step = grain(&all.values) * 12f64.sqrt();
    if step > 0.0 && jitter(&all.values) == 0.0 && found.peaks.iter().any(|p| p.height < 50.0 * step) {
        found.notes.push(format!("The values come in steps of {step}, which is coarse for the smallest peaks here. Export the run with more decimals if you can"));
    }
    // A rise already under way at the first point has no visible start, so its area means nothing.
    if set.from_min.is_none_or(|t| t <= sig.start_min) {
        let whole = |p: &Peak| p.start_min > sig.time(2) || p.width_half_min.is_some_and(|w| p.retention_min - p.start_min > 2.0 * w);
        for p in found.peaks.iter().filter(|p| !whole(p)) {
            found.notes.push(format!("A peak at {:.3} {} was left out, because the run starts on its side", p.retention_min, sig.along()));
        }
        found.peaks.retain(whole);
    }
    found.peaks.retain(|p| p.area > 0.0);
    if set.min_height.is_none() && set.slope.is_none() {
        ripple(&part, &mut found);
        rough(&part, w, &mut found);
        sift(sig, set, w, &mut found);
    }
    found
}

/// Numbers in a sentence, the first few of them.
fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        many if many.len() > 6 => format!("{} and {} more places, the last at {}", many[..5].join(", "), many.len() - 6, many[many.len() - 1]),
        many => format!("{} and {}", many[..many.len() - 1].join(", "), many[many.len() - 1]),
    }
}

/// The part of a trace that is wider than a few peaks.
fn slow(sig: &Signal, w: Widths) -> Vec<f64> {
    let n = sig.values.len();
    let wide = w.at(sig.time(n - 1)) / sig.step_min;
    let mut knots = knots(&sig.values, &vec![true; n], ((wide / 2.0) as usize).max(1), 1);
    let held = opened(&knots, 2.5 * wide, 0.0);
    knots.iter_mut().zip(held).for_each(|(k, h)| k.1 = h);
    curve(&knots, n)
}

/// A room that warms and cools, or a pump that cannot settle, makes the baseline swing slowly: its
/// highs and lows take turns in even steps and by the same height through the whole run. Gives the
/// time from crest to crest and the height.
fn swell(sig: &Signal, slow: &[f64]) -> Option<(f64, f64)> {
    let n = slow.len();
    let every = (n / 2000).max(1);
    let thin: Vec<(f64, f64)> = (0..n).step_by(every).map(|i| (i as f64, slow[i])).collect();
    // The climb of the whole run is not part of the wave.
    let climb = usual_slope(&thin.iter().step_by((thin.len() / 200).max(1)).copied().collect::<Vec<_>>());
    let level: Vec<f64> = thin.iter().map(|(x, v)| v - climb * x).collect();
    let (lo, hi) = level.iter().fold((f64::MAX, f64::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
    let least = 0.5 * (hi - lo);
    if hi - lo < 10.0 * noise(&sig.values) || hi - lo <= 0.0 {
        return None;
    }
    // Every turn that is followed by at least half of the whole swing.
    let (mut turns, mut far, mut up): (Vec<usize>, usize, Option<bool>) = (vec![], 0, None);
    let mut low = 0;
    for i in 1..level.len() {
        match up {
            None => {
                if level[i] > level[far] { far = i }
                if level[i] < level[low] { low = i }
                if level[i] - level[low] > least { (up, far) = (Some(true), i); turns.push(low) }
                else if level[far] - level[i] > least { up = Some(false); turns.push(far); far = i }
            }
            Some(true) if level[i] >= level[far] => far = i,
            Some(false) if level[i] <= level[far] => far = i,
            Some(rising) if (level[i] - level[far]).abs() > least => { turns.push(far); (up, far) = (Some(!rising), i) }
            _ => (),
        }
    }
    // From crest to crest and from low to low. The first turn can be where the run starts.
    let steps: Vec<f64> = turns.iter().skip(1).zip(turns.iter().skip(3)).map(|(a, b)| (b - a) as f64).collect();
    if steps.len() < 4 {
        return None;
    }
    let usual = middle(steps.clone());
    let covered = (turns[turns.len() - 1] - turns[1]) as f64 + usual;
    // A peak on a crest moves its top to one side, so a few may be off.
    let off = |by: f64| steps.iter().filter(|s| (*s / usual - 1.0).abs() > by).count();
    (off(0.45) == 0 && 4 * off(0.15) <= steps.len() && covered > 0.75 * level.len() as f64)
        .then(|| (usual * every as f64 * sig.step_min, hi - lo))
}

/// Searches again with a slow wave taken out: whatever is wider than a few peaks is the wave.
fn still(sig: &Signal, set: &Settings, w: Widths, wave: &[f64], found: &mut Found) {
    let flat = Signal { values: sig.values.iter().zip(wave).map(|(v, g)| v - g).collect(), ..sig.clone() };
    found.peaks.clear();
    found.bare.clear();
    found.dips.clear();
    found.notes.retain(|n| !n.starts_with("The trace is still") && !n.starts_with("Peaks fill"));
    let thin = thinned(&flat, w.narrowest);
    let least = visible(&flat, &thin, || noise(&flat.values));
    for mut layer in layers(&thin, set, w, least) {
        if set.overlap != Overlap::Drop {
            unmerge(&flat, set, &mut layer);
        }
        found.peaks.append(&mut layer.peaks);
    }
    // What the wave leaves behind is still far wider than a peak.
    found.peaks.retain(|p| p.width_half_min.is_some_and(|v| v < 2.5 * w.at(p.retention_min)));
    for p in &mut found.peaks {
        let line = p.clone();
        let at = |i: usize| drawn(&line, sig.time(i)) + wave[i];
        let (a, b) = (index(sig, p.start_min), index(sig, p.end_min));
        p.baseline = [at(a), at(b)];
        p.baseline_curve = Some(traced(sig, a, b, &at));
        for q in p.outline.iter_mut().flatten() {
            q[1] += wave[index(sig, q[0])];
        }
    }
}

/// The ground under one peak: a smooth curve through the trace on both sides of it.
struct Ground {
    /// Its feet, as places in the trace.
    from: usize,
    to: usize,
    /// Powers of the distance from the top, in widths.
    curve: [f64; 4],
    area: f64,
}

/// The curve of the lowest degree that runs through the trace beside a peak as well as its noise
/// allows, for the closest feet at which the area no longer hangs on where they stand.
fn ground(sig: &Signal, p: &Peak, wide: f64, noise: f64, taboo: &dyn Fn(f64, f64) -> bool) -> Option<Ground> {
    let (y, n) = (&sig.values, sig.values.len());
    let long = (1.5 * wide).max(10.0 * sig.step_min);
    let mut last: Option<Ground> = None;
    for (f, b) in [(1.3, 1.3), (1.6, 1.6), (1.6, 2.2), (2.0, 2.0), (2.0, 3.0), (2.6, 2.6), (2.6, 4.0)] {
        let (from, to) = (p.retention_min - f * wide, p.retention_min + b * wide);
        if from - long < sig.start_min || to + long > sig.time(n - 1) || taboo(from - long, to + long) {
            continue;
        }
        let (a, b, far_a, far_b) = (index(sig, from), index(sig, to), index(sig, from - long), index(sig, to + long));
        let x = |i: usize| (sig.time(i) - p.retention_min) / wide;
        let beside: Vec<(f64, f64)> = (far_a..=a).chain(b..=far_b).map(|i| (x(i), y[i])).collect();
        for degree in 1..=3 {
            let Some(curve) = power_fit(&beside, degree) else { continue };
            let at = |x: f64| curve[0] + x * (curve[1] + x * (curve[2] + x * curve[3]));
            // Every quarter of either side has to lie on it.
            let on = [a + 1 - far_a, far_b + 1 - b].iter().scan(0, |k, len| { *k += len; Some((*k - len, *len)) }).all(|(first, len)| {
                beside[first..first + len].chunks(len.div_ceil(4)).all(|c| (c.iter().map(|(x, y)| y - at(*x)).sum::<f64>() / c.len() as f64).abs() < (4.0 * noise / (c.len() as f64).sqrt()).max(0.001 * p.height))
            });
            if !on {
                continue;
            }
            let net = |i: usize| y[i] - at(x(i));
            let area = (a..b).map(|i| (net(i) + net(i + 1)) / 2.0).sum::<f64>() * sig.step_min * sig.area_factor();
            let found = Ground { from: a, to: b, curve, area };
            if last.as_ref().is_some_and(|g| (g.area / area - 1.0).abs() < 0.02) {
                return last;
            }
            last = Some(found);
            break;
        }
    }
    None
}

/// Least squares: y as powers of x up to this degree.
fn power_fit(points: &[(f64, f64)], degree: usize) -> Option<[f64; 4]> {
    weighted_fit(&points.iter().map(|&(x, y)| (x, y, 1.0)).collect::<Vec<_>>(), degree)
}

/// The same with a weight for the distance of each point.
fn weighted_fit(points: &[(f64, f64, f64)], degree: usize) -> Option<[f64; 4]> {
    let m = degree + 1;
    if points.len() < 2 * m {
        return None;
    }
    let mut a = [[0.0; 5]; 4];
    for &(x, y, w) in points {
        let powers = [w, w * x, w * x * x, w * x * x * x];
        for i in 0..m {
            (0..m).for_each(|j| a[i][j] += powers[i] * powers[j]);
            a[i][4] += powers[i] * w * y;
        }
    }
    for i in 0..m {
        let top = (i..m).max_by(|&p, &q| a[p][i].abs().total_cmp(&a[q][i].abs()))?;
        a.swap(i, top);
        if a[i][i].abs() < 1e-12 {
            return None;
        }
        for r in (0..m).filter(|r| *r != i) {
            let k = a[r][i] / a[i][i];
            (0..5).for_each(|j| a[r][j] -= k * a[i][j]);
        }
    }
    let mut out = [0.0; 4];
    (0..m).for_each(|i| out[i] = a[i][4] / a[i][i]);
    Some(out)
}

/// A small peak that rides on the tail of a larger one.
const RIDER: &str = "TT";

/// A cut at the valley gives a small peak on the tail of a large one all of the tail beneath it,
/// often more than its own area. The tail beside it shows how it runs on below. So the small peak is
/// measured from there, and what lies under it goes back to the large one.
fn skim(sig: &Signal, found: &mut Found) {
    let y = &sig.values;
    let touch = |p: &Peak, q: &Peak| p.end_min == q.start_min && p.kind != "Fit" && q.kind != "Fit";
    let loud = noise(y);
    // On a high tail they need not touch: the trace stays high between them.
    let high = |from: &Peak, p: &Peak, q: &Peak| {
        let net = |t: f64| y[index(sig, t)] - from.baseline[0];
        let foot = net(p.end_min).max(net(q.start_min));
        q.kind != "Fit" && p.end_min <= q.start_min && q.start_min - p.end_min < 4.0 * q.width_half_min.unwrap_or(0.0) && foot > (0.005 * from.height).max(20.0 * loud) && (index(sig, p.end_min)..=index(sig, q.start_min)).all(|i| y[i] - from.baseline[0] > 0.4 * foot)
    };
    let mut riders: Vec<String> = vec![];
    let mut k = 0;
    while k < found.peaks.len() {
        let mut last = k;
        let mut tallest = k;
        while last + 1 < found.peaks.len() && (touch(&found.peaks[last], &found.peaks[last + 1]) || found.peaks[tallest].kind != "Fit" && high(&found.peaks[tallest], &found.peaks[last], &found.peaks[last + 1])) {
            last += 1;
            if found.peaks[last].height > found.peaks[tallest].height {
                tallest = last;
            }
        }
        let (first, group) = (k, found.peaks[k..=last].to_vec());
        k = last + 1;
        let Some(big) = (0..group.len()).max_by(|&a, &b| group[a].height.total_cmp(&group[b].height)) else { continue };
        let Some(broad) = group[big].width_half_min.or_else(|| width_above(sig, &group[big])) else { continue };
        // Where the group ends high up while the trace goes on falling, the tail runs on to the ground.
        let (start, base) = (group[big].start_min, group[big].baseline[0]);
        let foot = group[group.len() - 1].baseline[1].max(group[big].baseline[1]) - base;
        let loose = group.windows(2).any(|w| w[0].end_min != w[1].start_min);
        let mut runs_on: Option<(f64, f64)> = None;
        if big < group.len() - 1 && (loose || foot > 0.02 * group[big].height) {
            let len = ((0.5 * broad / sig.step_min) as usize).max(10);
            let stop = found.peaks.get(last + 1).map_or(y.len(), |q| index(sig, q.start_min));
            let mean = |i: usize| y[i..i + len].iter().sum::<f64>() / len as f64;
            let mut at = index(sig, group[group.len() - 1].end_min);
            let still = 4.0 * noise_near(sig, sig.time(at), sig.time(at) + broad).max(grain(y)) / (len as f64).sqrt();
            while at + 2 * len <= stop && mean(at + len) < mean(at) - still {
                at += len;
            }
            if at + len <= stop && mean(at) - base < 0.5 * foot {
                runs_on = Some((sig.time(at), mean(at)));
            }
        }
        let level = |t: f64| match runs_on {
            Some((end, low)) => base + (low - base) * (t - start) / (end - start),
            None => drawn(group.iter().find(|p| t <= p.end_min).unwrap_or(&group[group.len() - 1]), t),
        };
        let mut own = vec![];
        for j in big + 1..group.len() {
            let p = &group[j];
            let Some(wide) = width_above(sig, p) else { break };
            // It has to hold far less than the peak it rides on, and to stand on its tail, not its side.
            let (at, beside) = (index(sig, p.retention_min), (1.3 * wide / sig.step_min) as usize);
            let foot = (y[at.saturating_sub(beside)] + y[(at + beside).min(y.len() - 1)]) / 2.0;
            let high = y[at] - foot;
            if wide < 5.0 * sig.step_min || high <= 0.0 || 5.0 * high * wide > group[big].height * broad || p.retention_min - group[big].retention_min < 3.0 * wide.max(broad / 3.0) {
                break;
            }
            let noise = noise_near(sig, p.start_min, p.end_min).max(grain(y));
            let near = |q: Option<&Peak>, side: f64| q.map(|q| q.retention_min + side * 1.3 * width_above(sig, q).or(q.width_half_min).unwrap_or(wide).min(3.0 * wide));
            let left = if j == big + 1 { group[big].retention_min + 0.7 * broad } else { near(group.get(j - 1), 1.0).unwrap_or(f64::MIN) };
            let right = near(found.peaks.get(first + j + 1), -1.0).unwrap_or(f64::MAX);
            let Some((g, sure)) = tail_under(sig, p, wide, noise, (left, right), &level) else { break };
            let mut q = measure(sig, y, Span { start: g.0, apex: at, end: g.0 + g.1.len() - 1 }, &|i| g.1[i.clamp(g.0, g.0 + g.1.len() - 1) - g.0], RIDER.into());
            q.baseline_curve = Some(traced(sig, g.0, g.0 + g.1.len() - 1, &|i| g.1[i.clamp(g.0, g.0 + g.1.len() - 1) - g.0]));
            // Where next to nothing of the tail is left, a cut says the same and leaves the trace as it is.
            let gain = p.area / q.area - 1.0;
            if q.area <= 0.0 || runs_on.is_none() && gain < if sure { 0.03 } else { 0.25 } {
                break;
            }
            if !sure {
                q.warnings.push(format!("Rides on the tail of the peak at {:.3} {}. The trace beside it does not show well how that tail runs on below it, so its area may be off", group[big].retention_min, sig.along()));
            }
            own.push(q);
        }
        if own.is_empty() {
            continue;
        }
        if loose && runs_on.is_none() || runs_on.is_some() && own.len() < group.len() - 1 - big {
            continue;
        }
        let mut end = group[big + own.len()].clone();
        if let Some((t, low)) = runs_on {
            (end.end_min, end.baseline[1], end.kind) = (t, low, "BB".into());
        }
        let p = &mut found.peaks[first + big];
        let (a, b) = (index(sig, p.start_min), index(sig, end.end_min));
        let net = |i: usize| y[i] - level(sig.time(i));
        let all = (a..b).map(|i| (net(i) + net(i + 1)) / 2.0).sum::<f64>() * sig.step_min * sig.area_factor();
        p.riders = own.iter().map(|q| q.area).sum();
        p.area = all - p.riders;
        let bend: Vec<[f64; 2]> = if runs_on.is_some() { vec![[start, base], [end.end_min, end.baseline[1]]] } else { group[big..=big + own.len()].iter().flat_map(|q| q.baseline_curve.clone().unwrap_or(vec![[q.start_min, q.baseline[0]], [q.end_min, q.baseline[1]]])).collect() };
        let straight = |t: f64| bend[0][1] + (end.baseline[1] - bend[0][1]) * (t - bend[0][0]) / (end.end_min - bend[0][0]);
        let bent = bend.iter().any(|q| (q[1] - straight(q[0])).abs() > 1e-6 * p.height);
        (p.end_min, p.baseline[1]) = (end.end_min, end.baseline[1]);
        p.baseline_curve = bent.then_some(bend);
        p.kind = format!("{}{}", &p.kind[..1], &end.kind[1..]);
        // The trace, and under each rider the tail.
        let under = |i: usize| own.iter().filter(|q| sig.time(i) > q.start_min && sig.time(i) < q.end_min).filter_map(|q| q.baseline_curve.is_some().then(|| drawn(q, sig.time(i)))).next().unwrap_or(y[i]);
        let (by, line) = (((b - a) / 600).max(1), p.baseline_curve.clone().unwrap_or(vec![[p.start_min, p.baseline[0]], [p.end_min, p.baseline[1]]]));
        p.outline = Some(line[..1].iter().copied().chain((a..b).step_by(by).chain([b]).map(|i| [sig.time(i), under(i)])).chain(line.iter().rev().copied()).collect());
        if big == 0 {
            p.peak_to_valley = None;
        }
        if big + own.len() == group.len() - 1 && big == 0 {
            p.warnings.retain(|w| !w.starts_with("Fitted curves did not match") && !w.starts_with("Too many merged peaks"));
        }
        riders.extend(own.iter().map(|q| format!("{:.3}", q.retention_min)));
        for (j, q) in own.into_iter().enumerate() {
            found.peaks[first + big + 1 + j] = q;
        }
    }
    let along = sig.along();
    match riders.as_slice() {
        [] => (),
        [one] => found.notes.push(format!("The peak at {one} {along} rides on the tail of a larger one. It is measured from that tail, and the tail below it counts for the larger peak")),
        _ => found.notes.push(format!("The peaks at {} {along} ride on the tail of a larger one. They are measured from that tail, and the tail below them counts for the larger peak", listed(&riders))),
    }
}

/// The level of the tail under a small peak, from one foot to the other, and whether the trace
/// beside it settles that. A tail dies away ever more slowly, so it is drawn as an exponential, or
/// one whose rate changes, above the baseline of the whole group. Where neither runs through both
/// sides as well as the noise allows, a plain curve is tried.
fn tail_under(sig: &Signal, p: &Peak, wide: f64, noise: f64, free: (f64, f64), level: &dyn Fn(f64) -> f64) -> Option<((usize, Vec<f64>), bool)> {
    let (y, n) = (&sig.values, sig.values.len());
    let long = (1.5 * wide).max(10.0 * sig.step_min);
    let x = |i: usize| (sig.time(i) - p.retention_min) / wide;
    let over = |i: usize| y[i] - level(sig.time(i));
    let mut last: Option<(usize, Vec<f64>, f64)> = None;
    for (f, b) in [(1.3, 1.3), (1.6, 1.6), (1.6, 2.2), (2.0, 2.0), (2.0, 3.0), (2.6, 2.6), (2.6, 4.0)] {
        let (from, to) = (p.retention_min - f * wide, p.retention_min + b * wide);
        let (left, right) = ((from - long).max(free.0).max(sig.start_min), (to + long).min(free.1).min(sig.time(n - 1)));
        if from - left < 0.3 * long || right - to < 0.3 * long {
            continue;
        }
        let (a, b, far_a, far_b) = (index(sig, from), index(sig, to), index(sig, left), index(sig, right));
        let beside: Vec<(f64, f64)> = (far_a..=a).chain(b..=far_b).map(|i| (x(i), over(i))).collect();
        for way in 0..5 {
            let curve = match way {
                0 | 1 => decay_fit(&beside, way + 1),
                _ => power_fit(&beside, way - 1),
            };
            let Some(c) = curve else { continue };
            let at = |x: f64| { let v = c[0] + x * (c[1] + x * (c[2] + x * c[3])); if way < 2 { v.exp() } else { v } };
            // Every quarter of either side has to lie on it.
            let on = [(0, a + 1 - far_a), (a + 1 - far_a, far_b + 1 - b)].iter().all(|&(first, len)| {
                beside[first..first + len].chunks(len.div_ceil(4)).all(|c| (c.iter().map(|(x, y)| y - at(*x)).sum::<f64>() / c.len() as f64).abs() < (4.0 * noise / (c.len() as f64).sqrt()).max(0.002 * p.height))
            });
            if !on {
                continue;
            }
            let area = (a..=b).map(|i| over(i) - at(x(i))).sum::<f64>();
            let ground = (a..=b).map(|i| level(sig.time(i)) + at(x(i))).collect();
            if let Some((a, ground, _)) = last.take_if(|g| (g.2 / area - 1.0).abs() < 0.02) {
                return Some(((a, ground), true));
            }
            last = Some((a, ground, area));
            break;
        }
    }
    if let Some((a, ground, _)) = last.filter(|g| g.2 > 0.0) {
        return Some(((a, ground), false));
    }
    // From foot to foot, dying away evenly.
    let (from, to) = ((p.retention_min - 1.5 * wide).max(p.start_min).max(free.0.min(p.retention_min - wide)), (p.retention_min + 1.5 * wide).min(p.end_min).min(free.1.max(p.retention_min + wide)));
    let (a, b) = (index(sig, from), index(sig, to));
    let few = ((0.1 * wide / sig.step_min) as usize).min(20);
    let near = |i: usize| (i.saturating_sub(few)..=(i + few).min(n - 1)).map(over).sum::<f64>() / ((i + few).min(n - 1) - i.saturating_sub(few) + 1) as f64;
    let (l, r) = (near(a), near(b));
    if l <= 0.0 || r <= 0.0 || b < a + 4 {
        return None;
    }
    Some(((a, (a..=b).map(|i| level(sig.time(i)) + l * (r / l).powf((i - a) as f64 / (b - a) as f64)).collect()), false))
}

/// Least squares: y as an exponential of powers of x up to this degree.
fn decay_fit(points: &[(f64, f64)], degree: usize) -> Option<[f64; 4]> {
    let usual = points.iter().map(|p| p.1).sum::<f64>() / points.len() as f64;
    let mut c = [usual.max(f64::MIN_POSITIVE).ln(), 0.0, 0.0, 0.0];
    if usual <= 0.0 {
        return None;
    }
    for _ in 0..12 {
        // Straightened where the curve is now, each point weighted as the straightening asks.
        let bent: Vec<(f64, f64, f64)> = points.iter().map(|&(x, y)| {
            let at = c[0] + x * (c[1] + x * c[2]);
            let e = at.exp();
            (x, at + (y - e) / e, e / usual)
        }).collect();
        let next = weighted_fit(&bent, degree)?;
        let far = points.iter().map(|&(x, _)| (next[0] - c[0] + x * (next[1] - c[1] + x * (next[2] - c[2]))).abs()).fold(0.0, f64::max);
        if !far.is_finite() {
            return None;
        }
        // A long step is cut short: the curve is only straight nearby.
        let part = (1.0 / far.max(f64::MIN_POSITIVE)).min(1.0);
        (0..4).for_each(|i| c[i] += part * (next[i] - c[i]));
        if far < 1e-6 {
            break;
        }
    }
    Some(c)
}

/// On ground that moves, a peak's feet can slide far down a slope that is not its own: the side of a
/// slow wave, or the long tail of the solvent. Where the trace on both sides of the peak lies on one
/// smooth curve and the feet stand well beyond it, the peak is measured from that curve.
///
/// A tail of the peak itself also reaches far, and has to stay. It sinks ever more slowly, and in
/// front of the peak there is nothing like it.
fn snug(sig: &Signal, found: &mut Found, waves: bool) {
    let y = &sig.values;
    let tops: Vec<(f64, f64, f64)> = found.peaks.iter().map(|p| (p.retention_min, p.width_half_min.unwrap_or(0.0), p.height)).collect();
    for k in 0..found.peaks.len() {
        let p = &found.peaks[k];
        if p.height <= 0.0 || p.kind == "Fit" && !waves || p.kind == RIDER || p.riders > 0.0 || p.warnings.iter().any(|w| w.starts_with(PLATEAU)) {
            continue;
        }
        // The width as it is above the ground right beside the top: what lies below can be anything.
        let Some(wide) = width_above(sig, p) else { continue };
        if wide < 5.0 * sig.step_min {
            continue;
        }
        let (front, back) = ((p.retention_min - p.start_min) / wide, (p.end_min - p.retention_min) / wide);
        let rides = k > 0 && p.kind.starts_with('V') && tops[k - 1].2 > 5.0 * p.height && p.retention_min - tops[k - 1].0 > 3.0 * wide.max(tops[k - 1].1);
        // Its own tail stands above the line to the far foot, and sinks ever more slowly towards it.
        let net = |i: usize| y[i] - drawn(p, sig.time(i));
        let own_tail = |near: usize, foot: usize| {
            let (a, b) = (near.min(foot), near.max(foot));
            let (l, r, high) = (net(a), net(b), net(near));
            let under = (a..=b).map(|i| l + (r - l) * (i - a) as f64 / (b - a).max(1) as f64 - net(i)).sum::<f64>() / (b - a + 1) as f64;
            high > 0.0 && under > 0.03 * high
        };
        let slides = front > 3.0 && !own_tail(index(sig, p.retention_min - 2.0 * wide), index(sig, p.start_min))
            || back > 3.0 && !own_tail(index(sig, p.retention_min + 2.0 * wide), index(sig, p.end_min));
        if !rides && !slides && !waves {
            continue;
        }
        let noise = noise_near(sig, p.start_min, p.end_min).max(grain(y));
        let taboo = |a: f64, b: f64| tops.iter().enumerate().any(|(j, t)| j != k && t.0 + 1.3 * t.1.min(3.0 * wide) > a && t.0 - 1.3 * t.1.min(3.0 * wide) < b);
        let Some(g) = ground(sig, p, wide, noise, &taboo) else { continue };
        if g.area <= 0.0 || (g.area / p.area - 1.0).abs() < 0.03 {
            continue;
        }
        let at = |i: usize| { let x = (sig.time(i) - p.retention_min) / wide; g.curve[0] + x * (g.curve[1] + x * (g.curve[2] + x * g.curve[3])) };
        let mut q = measure(sig, y, Span { start: g.from, apex: index(sig, p.retention_min), end: g.to }, &at, "BB".into());
        q.baseline_curve = Some(traced(sig, g.from, g.to, &at));
        found.peaks[k] = q;
    }
}

/// The width at half height above the line between two places close by on either side.
fn width_above(sig: &Signal, p: &Peak) -> Option<f64> {
    let (first, b) = (index(sig, p.start_min), index(sig, p.end_min));
    let mut wide = p.width_half_min? / sig.step_min;
    let y = smooth(&sig.values[first..=b], ((wide / 6.0) as usize).clamp(1, 1000)).0;
    let (a, top, b) = (0, index(sig, p.retention_min).clamp(first, b) - first, b - first);
    for _ in 0..12 {
        let reach = (1.5 * wide).ceil() as usize;
        let (l, r) = (top.saturating_sub(reach).max(a), (top + reach).min(b));
        if l + 2 >= top || top + 2 >= r {
            return None;
        }
        let line = |i: usize| y[l] + (y[r] - y[l]) * (i - l) as f64 / (r - l) as f64;
        let half = (y[top] - line(top)) / 2.0;
        if half <= 0.0 {
            return None;
        }
        let left = (l..top).rev().find(|&i| y[i] - line(i) < half)?;
        let right = (top + 1..=r).find(|&i| y[i] - line(i) < half)?;
        let next = (right - left) as f64 - 1.0;
        if (next / wide - 1.0).abs() < 0.05 {
            wide = next;
            break;
        }
        wide = next.max(2.0);
    }
    Some(wide * sig.step_min)
}

/// Pump strokes and mains hum draw a wave through the whole run, and every crest of it looks like a
/// peak. They are as high and as far apart as each other from the first minute to the last, with no
/// level ground between them. No mixture does that: nothing comes out before the solvent front.
fn ripple(sig: &Signal, found: &mut Found) {
    if found.peaks.len() < 12 {
        return;
    }
    let usual = middle(found.peaks.iter().map(|p| p.height).collect());
    let alike: Vec<&Peak> = found.peaks.iter().filter(|p| p.height > 0.5 * usual && p.height < 1.8 * usual).collect();
    let (length, first, last) = (sig.step_min * sig.values.len() as f64, sig.start_min, sig.time(sig.values.len() - 1));
    if alike.len() < 12 || alike[0].retention_min - first > 0.1 * length || last - alike[alike.len() - 1].retention_min > 0.1 * length {
        return;
    }
    let steps: Vec<f64> = alike.windows(2).map(|w| w[1].retention_min - w[0].retention_min).collect();
    let every = middle(steps.clone());
    // A wave is as high at its last crest as at its first, and never rests. Where the trace lies still
    // for half of the way from top to top, those are peaks: a ladder of sizes, or fractions.
    let from = index(sig, alike[0].retention_min);
    let to = index(sig, alike[alike.len() - 1].retention_min);
    let still = (from..=to).filter(|i| { let t = sig.time(*i); alike.iter().find(|p| t >= p.start_min && t <= p.end_min).is_none_or(|p| sig.values[*i] - drawn(p, t) < 0.1 * p.height) }).count();
    if 10 * still > 4 * (to - from + 1) {
        return;
    }
    // A crest or two can be hidden under a peak.
    let even = steps.iter().filter(|s| { let k = (*s / every).round().max(1.0); (*s / every - k).abs() < 0.2 }).count();
    let wide = middle(alike.iter().filter_map(|p| p.width_half_min).chain([0.0]).collect());
    if even * 10 < steps.len() * 8 || wide < 0.3 * every || every * (alike.len() as f64) < 0.5 * length {
        return;
    }
    let all = found.peaks.len();
    found.peaks.retain(|p| p.height >= 2.0 * usual);
    // Half a wave more or less inside its ends, and a baseline that starts on a crest or in a trough.
    for p in &mut found.peaks {
        let most = (usual * every / std::f64::consts::TAU + usual / 4.0 * (p.end_min - p.start_min)) * sig.area_factor() / p.area;
        if most > 0.02 {
            p.warnings.push(format!("The ripple of this trace can add up to {} to this area, or take it away", percent(most)));
        }
    }
    found.notes.push(format!("A regular ripple runs through the whole trace: a wave every {} {}, about {} {} high. {} of its crests were left out. It adds to or takes from every real peak, so do not trust peaks that are not many times higher. Pump strokes or air in the pump do this", short(every), sig.along(), short(usual), sig.units, all - found.peaks.len()));
}

/// The noise near a stretch, from point to point. A sharp peak with few points bends enough to look
/// like noise in second differences, and hardly at all in fourth ones.
fn noise_near(sig: &Signal, from: f64, to: f64) -> f64 {
    let (mid, reach) = ((from + to) / 2.0, ((to - from) / 2.0).max(30.0 * sig.step_min));
    let part = &sig.values[index(sig, mid - reach)..=index(sig, mid + reach)];
    jitter(part).min(rough_of(part))
}

/// Noise from fourth differences.
fn rough_of(y: &[f64]) -> f64 {
    median(y.windows(5).map(|w| (w[0] - 4.0 * w[1] + 6.0 * w[2] - 4.0 * w[3] + w[4]).abs()).collect()) / 0.674_489_750_2 / 70f64.sqrt()
}

/// A lamp that flickers for a while, or a detector switched to another range, is noisier in one part
/// of the run than in the rest. There a bump has to stand clear of the noise of that part.
fn rough(sig: &Signal, w: Widths, found: &mut Found) {
    let usual = noise(&sig.values);
    let mut gone: Vec<(f64, f64, f64)> = vec![];
    found.peaks.retain(|p| {
        let here = noise_near(sig, p.start_min, p.end_min);
        let low = here > 2.0 * usual && p.height < 10.0 * share(half_window(sig, w.at(p.retention_min))) * here;
        if low {
            gone.push((p.start_min, p.end_min, here));
        }
        !low
    });
    if let (Some(first), Some(last)) = (gone.first(), gone.last()) {
        let most = gone.iter().map(|g| g.2).fold(0.0, f64::max);
        found.notes.push(format!("Around {:.2} to {:.2} {} the trace is up to {:.0} times as noisy as in the rest of the run. {} there did not stand clear of that noise and {} left out", first.0, last.1, sig.along(), most / usual.max(f64::MIN_POSITIVE), if gone.len() == 1 { "One bump".into() } else { format!("{} bumps", gone.len()) }, if gone.len() == 1 { "was" } else { "were" }));
    }
}

/// Leaves out bumps that do not stand clear of the noise where they crowd a run, unless a smallest
/// height was chosen. Where the baseline wanders, its own bumps are found as peaks and the noise is
/// only measured between them, which makes it look too small. So they go in rounds, each with the
/// noise of what is left. A run with only a few keeps them: some are real (scripts/hard.py).
fn sift(sig: &Signal, set: &Settings, w: Widths, found: &mut Found) {
    let (all, fast) = (found.peaks.len(), noise(&sig.values));
    for _ in 0..8 {
        let mut tried = found.peaks.clone();
        if tried.is_empty() {
            break;
        }
        finish(sig, set, w, &mut tried, found.unquiet.clone(), None);
        // In a forest of bumps that hardly stand clear of what lies between them, those of the usual
        // height are the baseline too, also where no quiet stretch is left to compare them with. But
        // where they tower over the scatter from point to point, it is a crowd of real peaks that
        // leaves nothing quiet between them.
        let mut clear: Vec<f64> = tried.iter().filter_map(|p| p.signal_to_noise).collect();
        clear.sort_by(f64::total_cmp);
        let usual = middle(tried.iter().map(|p| p.height).collect());
        let forest = usual < 100.0 * fast && tried.len() >= 20 && clear.len() >= 8 && clear[clear.len() / 2] < 1.5 * DETECTED;
        let low: Vec<bool> = tried.iter().map(|p| p.signal_to_noise.is_some_and(|r| r < DETECTED) || forest && p.height < 3.0 * usual && p.signal_to_noise.is_none_or(|r| r < 2.0 * DETECTED)).collect();
        let n = low.iter().filter(|l| **l).count();
        let crowded = forest || n >= 8 && n * 4 >= low.len();
        if n == 0 || !(crowded || found.peaks.len() < all) {
            break;
        }
        let mut k = low.iter();
        found.peaks.retain(|_| !k.next().unwrap());
    }
    let gone = all - found.peaks.len();
    if gone > 0 {
        found.notes.push(format!("{gone} {} less than {DETECTED} times above the noise and {} left out. To decide yourself, set a smallest height under Method", if gone == 1 { "bump stands" } else { "bumps stand" }, if gone == 1 { "was" } else { "were" }));
    }
}

/// The quick part: hand edits, then everything that depends on neighbours.
pub fn complete(sig: &Signal, set: &Settings, mut found: Found, edits: &[Edit], void_min: Option<f64>) -> Found {
    let odd = strays(sig);
    let whole = (!odd.is_empty()).then(|| bridged(sig, &odd));
    let raw = whole.as_ref().unwrap_or(sig);
    let mut turned = found.folded.take().map(|values| Signal { values, ..raw.clone() });
    let w = Widths { narrowest: found.peak_width_min, widening: found.widening };
    if let Some(turned) = &mut turned {
        for e in edits {
            if let Edit::Set { start_min, end_min } = e {
                fold_under(turned, half_window(sig, w.at(*start_min)), *start_min, *end_min);
            }
        }
    }
    let sig = turned.as_ref().unwrap_or(raw);
    let own = if edits.is_empty() { vec![] } else { found.peaks.clone() };
    for (i, e) in edits.iter().enumerate() {
        let done = apply(sig, w, &mut found.peaks, &own, e);
        if !done.changed {
            found.notes.push(format!("Hand edit {} did nothing. {}", i + 1, done.text));
        }
        found.done.push(done);
    }
    found.peaks.sort_by(|a, b| a.retention_min.total_cmp(&b.retention_min));
    let unquiet = std::mem::take(&mut found.unquiet);
    finish(sig, set, w, &mut found.peaks, unquiet, void_min);
    // Where more than a spike was bridged, the peak above it is partly a guess.
    for (a, b) in rows(&odd).into_iter().filter(|(a, b)| b - a >= 2) {
        for p in found.peaks.iter_mut().filter(|p| sig.time(a) < p.end_min && sig.time(b) > p.start_min) {
            p.warnings.push("The signal dropped out for a moment under this peak, so its area is partly a guess".into());
        }
    }
    if turned.is_some() {
        for p in &mut found.peaks {
            let top = index(sig, p.retention_min);
            p.dip = sig.values[top] > raw.values[top];
            let base = p.clone();
            if let Some(outline) = p.outline.as_mut().filter(|_| p.dip) {
                outline.iter_mut().for_each(|q| q[1] = 2.0 * drawn(&base, q[0]) - q[1]);
            }
        }
        let n = found.peaks.iter().filter(|p| p.dip).count();
        if n > 0 {
            found.notes.push(format!("{} below the baseline {} counted as {}, as the method asks. Height and area are given as positive numbers", if n == 1 { "One dip".into() } else { format!("{n} dips") }, if n == 1 { "is" } else { "are" }, if n == 1 { "a peak" } else { "peaks" }));
        }
    }
    let below = found.peaks.iter().filter(|p| p.area < 0.0).count();
    if below > 0 {
        found.notes.push(format!("{} with a negative area. {} left out of every percentage and total", if below == 1 { "One peak".into() } else { format!("{below} peaks") }, if below == 1 { "It is" } else { "They are" }));
    }
    // A failed injection still shows bumps where the baseline wanders.
    let mut clear: Vec<f64> = found.peaks.iter().filter_map(|p| p.signal_to_noise).collect();
    if found.peaks.len() >= 20 && clear.len() >= 10 {
        clear.sort_by(f64::total_cmp);
        let half = clear[clear.len() / 2];
        if half < 10.0 {
            found.notes.push(format!("{} peaks, and half of those that can be compared with noise stand less than {} times above it. A wandering baseline or a failed injection looks like this. A smallest height under Method leaves the small ones out", found.peaks.len(), short(half)));
        }
    }
    found
}

fn index(sig: &Signal, t: f64) -> usize {
    (((t - sig.start_min) / sig.step_min).round().max(0.0) as usize).min(sig.values.len().saturating_sub(1))
}

/// How far up a peak the end of a hand baseline may stand before it cuts the peak, as part of its height.
const HIGH_END: f64 = 0.05;

/// Carries out one change by hand and says what came of it. `own` are the peaks as they were found.
fn apply(sig: &Signal, w: Widths, peaks: &mut Vec<Peak>, own: &[Peak], e: &Edit) -> Done {
    let along = sig.along();
    let inside = |p: &Peak, a: f64, b: f64| p.retention_min >= a.min(b) && p.retention_min <= a.max(b);
    let half = |t: f64| half_window(sig, w.at(t));
    let nothing = |text: String| Done { text, ..Done::default() };
    let count = |n: usize| if n == 1 { "one peak".to_string() } else { format!("{n} peaks") };
    let sum = |list: &[Peak]| list.iter().map(|p| p.area).sum::<f64>();
    match *e {
        Edit::Remove { start_min, end_min } => {
            let gone: Vec<Peak> = peaks.iter().filter(|p| inside(p, start_min, end_min)).cloned().collect();
            if gone.is_empty() {
                return nothing(format!("Remove: no peak has its top between {start_min:.3} and {end_min:.3} {along}"));
            }
            peaks.retain(|p| !inside(p, start_min, end_min));
            Done { changed: true, text: format!("Removed {} between {start_min:.3} and {end_min:.3} {along}", count(gone.len())), area_before: sum(&gone), area_after: 0.0 }
        }
        Edit::Set { start_min, end_min } => {
            let (from, to) = (start_min.min(end_min), start_min.max(end_min));
            let (a, b) = (index(sig, from), index(sig, to));
            if b < a + 3 {
                return nothing(format!("Draw baseline: too few points between {from:.3} and {to:.3} {along}. The run goes from {:.3} to {:.3} {along}", sig.start_min, sig.time(sig.values.len().saturating_sub(1))));
            }
            let gone: Vec<Peak> = peaks.iter().filter(|p| inside(p, from, to)).cloned().collect();
            peaks.retain(|p| !inside(p, from, to));
            let (s, _) = smooth(&sig.values, half(from));
            let (ya, yb) = (s[a], s[b]);
            let line = |i: usize| ya + (yb - ya) * (i as f64 - a as f64) / (b - a) as f64;
            let mut p = measure(sig, &s, Span { start: a, apex: a, end: b }, &line, "MM".into());
            p.manual = true;
            // An end that stands on the side of a peak cuts off whatever lies below the line.
            let high = [(sig.time(a), ya), (sig.time(b), yb)].into_iter().filter_map(|(t, y)| {
                let q = own.iter().filter(|q| t > q.start_min && t < q.end_min || (t == q.start_min || t == q.end_min) && inside(q, from, to)).max_by(|p, q| p.height.total_cmp(&q.height))?;
                let up = (y - drawn(q, t)) / q.height;
                (q.height > 0.0 && up > HIGH_END).then_some((up, t))
            }).max_by(|p, q| p.0.total_cmp(&q.0));
            let before = sum(&own.iter().filter(|q| inside(q, from, to)).cloned().collect::<Vec<_>>());
            if let Some((up, t)) = high {
                let less = if before > 0.0 && p.area < before { format!(", and leaves {:.0}% of the area found without it", 100.0 * (p.area / before).max(0.0)) } else { String::new() };
                p.warnings.push(format!("This hand baseline cuts through a peak: at {t:.3} {along} it stands at {:.0}% of the height{less}", 100.0 * up));
            }
            if gone.len() > 1 {
                p.warnings.push(format!("This hand baseline measures {} as one", count(gone.len())));
            }
            let done = Done { changed: true, text: format!("Measured one peak from {from:.3} to {to:.3} {along} in place of {}", if gone.is_empty() { "none".into() } else { count(gone.len()) }), area_before: sum(&gone), area_after: p.area };
            peaks.push(p);
            done
        }
        Edit::Split { at_min } => {
            let Some(k) = peaks.iter().position(|p| at_min > p.start_min && at_min < p.end_min) else { return nothing(format!("Split: there is no peak at {at_min:.3} {along}")) };
            let p = peaks[k].clone();
            let (a, m, b) = (index(sig, p.start_min), index(sig, at_min), index(sig, p.end_min));
            if m < a + 2 || b < m + 2 {
                return nothing(format!("Split: {at_min:.3} {along} is at the very edge of the peak"));
            }
            let (s, _) = smooth(&sig.values, half(at_min));
            let line = |i: usize| drawn(&p, sig.time(i));
            peaks.remove(k);
            let mut after = 0.0;
            for (x, y, kind) in [(a, m, "MV"), (m, b, "VM")] {
                let mut q = measure(sig, &s, Span { start: x, apex: x, end: y }, &line, kind.into());
                q.baseline_curve = p.baseline_curve.as_ref().map(|_| traced(sig, x, y, &line));
                q.manual = true;
                after += q.area;
                peaks.push(q);
            }
            Done { changed: true, text: format!("Cut the peak at {:.3} {along} in two at {at_min:.3} {along}", p.retention_min), area_before: p.area, area_after: after }
        }
    }
}

/// Starts the warning about a level bridge between two peaks.
const PLATEAU: &str = "The trace stays up between";

/// Valleys up to this part of the smaller peak's height are cut. The area a cut misplaces there is small.
const DEEP_VALLEY: f64 = 0.05;
/// Valleys up to this part are not worth a fit when the choice is ours.
const FIT_VALLEY: f64 = 0.15;

/// The drawn baseline at any time, carried on straight beyond its ends.
fn drawn(p: &Peak, t: f64) -> f64 {
    if let Some(c) = &p.baseline_curve {
        let k = c.partition_point(|q| q[0] < t).clamp(1, c.len() - 1);
        let (l, r) = (c[k - 1], c[k]);
        return l[1] + (r[1] - l[1]) * (t.clamp(c[0][0], c[c.len() - 1][0]) - l[0]) / (r[0] - l[0]);
    }
    p.baseline[0] + (p.baseline[1] - p.baseline[0]) * (t - p.start_min) / (p.end_min - p.start_min)
}

/// Replaces the cut between touching peaks with a fitted curve for each of them, and brings out
/// peaks that show only as a shoulder.
fn unmerge(sig: &Signal, set: &Settings, found: &mut Found) {
    let noise = noise(&sig.values);
    let always = set.overlap == Overlap::Fit;
    let mut out: Vec<Peak> = vec![];
    let mut rest = std::mem::take(&mut found.peaks).into_iter().peekable();
    // The trace near one time, steadied by averaging over a tenth of a peak width.
    let around = |at: f64, width: f64| {
        let (i, k) = (index(sig, at), ((width / sig.step_min / 20.0) as usize).max(1));
        let part = &sig.values[i.saturating_sub(k)..=(i + k).min(sig.values.len() - 1)];
        part.iter().sum::<f64>() / part.len() as f64
    };
    while let Some(first) = rest.next() {
        // Peaks that share more than the last of their tails belong together.
        let mut group = vec![first];
        while let Some(next) = rest.next_if(|q| {
            let p = &group[group.len() - 1];
            p.end_min == q.start_min && around(p.end_min, found.peak_width_min) - drawn(p, p.end_min) > 0.02 * p.height.min(q.height)
        }) {
            group.push(next);
        }
        let hidden: Vec<(usize, f64)> = group.iter().enumerate().flat_map(|(k, p)| p.shoulders.iter().map(move |t| (k, *t))).collect();
        let shallow = group.iter().any(|p| p.peak_to_valley.is_some_and(|r| r < 1.0 / FIT_VALLEY));
        if hidden.len() > 0 || group.len() > 1 && (shallow || always) {
            group = apart(sig, group, &hidden, noise, found.sway, &around);
        }
        out.append(&mut group);
    }
    found.peaks = out;
}

/// One group of merged peaks, each on its own fitted curve. The group comes back as it was, with a
/// warning, when no set of curves describes it.
fn apart(sig: &Signal, mut group: Vec<Peak>, hidden: &[(usize, f64)], noise: f64, sway: f64, around: &dyn Fn(f64, f64) -> f64) -> Vec<Peak> {
    let misfit = |group: &mut Vec<Peak>, why: &str| {
        // A deep valley is no comfort where what lies beyond it may be this peak's own slow front.
        let areas: Vec<f64> = group.iter().map(|p| p.area).collect();
        let much = |k: usize| [k.checked_sub(1), Some(k + 1)].into_iter().flatten().filter_map(|j| areas.get(j)).any(|a| *a > 0.05 * areas[k]);
        for (_, p) in group.iter_mut().enumerate().filter(|(k, p)| p.peak_to_valley.is_some_and(|r| r < 1.0 / DEEP_VALLEY || much(*k))) {
            p.warnings.push(format!("{why}. They were cut at the valley instead"));
        }
    };
    if group.len() + hidden.len() > 10 {
        misfit(&mut group, "Too many merged peaks in a row to fit curves to");
        return group;
    }
    let (from, to) = (index(sig, group[0].start_min), index(sig, group[group.len() - 1].end_min));
    let lines = group.clone();
    let base = |x: f64| drawn(lines.iter().find(|p| x <= p.end_min).unwrap_or(&lines[lines.len() - 1]), x);
    // Neighbouring points are averaged down to about 25 across the narrowest peak. That keeps
    // the information, evens out the noise and makes the fit quick.
    let narrow = group.iter().filter_map(|p| p.width_half_min).fold(f64::MAX, f64::min) / sig.step_min;
    let every = ((narrow / 25.0) as usize).clamp(1, 1000);
    let (t, y): (Vec<f64>, Vec<f64>) = sig.values[from..=to].chunks_exact(every).enumerate().map(|(k, v)| {
        let x = sig.time(from + k * every) + (every - 1) as f64 / 2.0 * sig.step_min;
        (x, v.iter().sum::<f64>() / every as f64 - base(x))
    }).unzip();
    let grain = noise / (every as f64).sqrt();
    let seen: Vec<Curve> = group.iter().map(|p| {
        let sigma = p.width_half_min.map_or((p.end_min - p.start_min) / 5.0, |w| w / 2.6);
        Curve { area: p.area.max(1e-9) / sig.area_factor(), centre: p.retention_min - 0.2 * sigma, sigma, tau: 0.4 * sigma }
    }).collect();
    let smallest = group.iter().map(|p| p.height).fold(f64::MAX, f64::min);
    let good = |f: &Fit, smallest: f64| f.left_over <= (1.3 * grain).max(0.03 * smallest) && sound(f);
    // Real peaks are not always of the shape these curves have. What is left over shows that, and then
    // the total is right but its division between the peaks is not.
    let doubt = |f: &Fit, smallest: f64| (f.left_over > (1.3 * grain).max(0.01 * smallest)).then(|| format!("These peaks have another shape than the fitted curves, which miss the trace by {} of the smallest peak's height. How the area is divided between them may be well off", percent(f.left_over / smallest)));
    let plain = separate(&t, &y, &seen, grain, sway).filter(|f| good(f, smallest));
    let without_them = |mut group: Vec<Peak>| {
        match &plain {
            // One curve on one peak says nothing the trace does not.
            Some(_) if group.len() == 1 => {}
            Some(f) => {
                group = group.iter().zip(&f.curves).map(|(p, c)| fitted(p, c, sig.area_factor(), &base)).collect();
                group.iter_mut().for_each(|p| p.warnings.extend(doubt(f, smallest)));
            }
            None => misfit(&mut group, "Fitted curves did not match these merged peaks and their areas may be well off"),
        }
        group
    };
    // Where curves without the shoulders explain the trace down to its noise, there are none.
    let explained = plain.as_ref().is_some_and(|f| f.left_over <= 1.3 * grain);
    if explained || hidden.is_empty() {
        group.iter_mut().for_each(|p| p.shoulders.clear());
        return without_them(group);
    }
    // A curve more for every shoulder.
    let mut all: Vec<(f64, Curve, usize, bool)> = seen.iter().enumerate().map(|(k, c)| (group[k].retention_min, *c, k, false)).collect();
    for &(k, at) in hidden {
        let c = seen[k];
        let area = 0.6 * (around(at, 2.6 * c.sigma) - base(at)).max(0.0) * c.sigma * 2.6;
        all[k].1.area = (all[k].1.area - area).max(0.3 * all[k].1.area);
        all.push((at, Curve { area: area.max(1e-9), centre: at, ..c }, k, true));
    }
    all.sort_by(|p, q| p.0.total_cmp(&q.0));
    let guess: Vec<Curve> = all.iter().map(|g| g.1).collect();
    let least = |f: &Fit| f.curves.iter().map(|c| c.top().1).fold(f64::MAX, f64::min);
    // Its curve has to stand where the shoulder is. One that slides under the main peak only
    // mends that peak's shape.
    let stays = |f: &Fit| f.curves.iter().zip(&all).all(|(c, g)| !g.3 || {
        let (l, r) = c.sides(0.5);
        (c.top().0 - g.0).abs() < 0.6 * (l + r) && f.curves.iter().all(|o| o.centre == c.centre || (o.top().0 - c.top().0).abs() > 0.4 * (l + r))
    });
    // Two peaks side by side went through the same column and are about as wide. A second curve that
    // is much wider describes a slow tail, not a second peak. A tail never makes a narrower one, so
    // that may ride on a peak that tails badly, where the curves then explain all there is.
    let rides = |f: &Fit| f.left_over <= 1.3 * grain && plain.as_ref().is_none_or(|p| p.left_over > 10.0 * grain);
    let alike = |f: &Fit| f.curves.iter().zip(&all).filter(|(_, g)| g.3).all(|(c, g)| {
        let wide = |c: &Curve| { let (l, r) = c.sides(0.5); l + r };
        let own = f.curves.iter().zip(&all).find(|(_, o)| o.2 == g.2 && !o.3).map_or(0.0, |(o, _)| wide(o));
        wide(c) < 1.4 * own && (own < 1.4 * wide(c) || rides(f))
    });
    let Some(f) = separate(&t, &y, &guess, grain, sway).filter(|f| good(f, smallest.min(least(f))) && least(f) > 5.0 * noise && stays(f) && alike(f) && plain.as_ref().is_none_or(|p| f.left_over < 0.5 * p.left_over)) else {
        return without_them(group);
    };
    let mut whole: Vec<Peak> = f.curves.iter().zip(&all).map(|(c, &(.., k, extra))| {
        let mut p = fitted(&group[k], c, sig.area_factor(), &base);
        p.shoulders.clear();
        p.warnings.extend(doubt(&f, smallest.min(least(&f))));
        if extra {
            p.warnings.push("Shows only as a shoulder on its neighbour. Its size comes from the fitted curves".into());
        }
        p
    }).collect();
    // Each keeps the stretch between the points halfway to its neighbours.
    for k in 1..whole.len() {
        if whole[k - 1].end_min != whole[k].start_min {
            let (from, to) = (whole[k - 1].start_min, whole[k].end_min);
            let between = sig.time(index(sig, ((whole[k - 1].retention_min + whole[k].retention_min) / 2.0).clamp(from + 0.1 * (to - from), to - 0.1 * (to - from))));
            for (p, side) in [(k - 1, 1), (k, 0)] {
                whole[p].baseline[side] = base(between);
                whole[p].baseline_curve = None;
            }
            (whole[k - 1].end_min, whole[k].start_min) = (between, between);
        }
    }
    whole
}

/// Peaks beside each other in one run have much the same shape. Curves that do not are a sign that
/// the numbers fit the trace for the wrong reason.
fn sound(f: &Fit) -> bool {
    let wide: Vec<f64> = f.curves.iter().map(|c| { let (l, r) = c.sides(0.5); l + r }).collect();
    let (least, most) = wide.iter().fold((f64::MAX, 0.0f64), |(a, b), w| (a.min(*w), b.max(*w)));
    most < 3.0 * least && f.curves.windows(2).all(|w| w[0].top().0 < w[1].top().0)
}

/// The peak with the measures of its fitted curve.
fn fitted(p: &Peak, c: &Curve, factor: f64, base: &dyn Fn(f64) -> f64) -> Peak {
    let (top, height) = c.top();
    let sides = |part| c.sides(part);
    let ((l, r), (l5, r5), (l10, r10), (l0, r0)) = (sides(0.5), sides(0.05), sides(0.1), sides(0.002));
    Peak {
        retention_min: top,
        height,
        area: c.area * factor,
        width_half_min: Some(l + r),
        plates: plates(top, l + r),
        tailing: Some((l5 + r5) / (2.0 * l5)),
        asymmetry: Some(r10 / l10),
        kind: "Fit".into(),
        outline: Some((0..=80).map(|k| top - l0 + (l0 + r0) * k as f64 / 80.0).map(|x| [x, base(x) + c.at(x)]).collect()),
        ..p.clone()
    }
}

/// Signal to noise from which something counts as detected (ICH Q2 names 3 to 1).
const DETECTED: f64 = 3.0;

fn finish(sig: &Signal, set: &Settings, usual: Widths, peaks: &mut [Peak], unquiet: Vec<(f64, f64)>, void_min: Option<f64>) {
    let along = sig.along();
    let total: f64 = peaks.iter().map(|p| p.area).filter(|a| *a > 0.0).sum();
    let mut busy = unquiet;
    let chosen = [set.from_min.map(|t| (f64::MIN, t)), set.to_min.map(|t| (t, f64::MAX))];
    busy.extend(peaks.iter().map(|p| (p.start_min, p.end_min)));
    busy.extend(chosen.into_iter().flatten());
    let fast = noise(&sig.values);
    let sizes: Vec<(f64, f64, Option<f64>)> = peaks.iter().map(|p| (p.retention_min, p.height, p.width_half_min)).collect();
    let spans: Vec<(f64, f64, f64)> = peaks.iter().map(|p| (p.start_min, p.end_min, p.height)).collect();
    let tall_spans = |height: f64| spans.iter().filter(|s| s.2 > 0.05 * height).map(|s| (s.0, s.1)).chain(chosen.into_iter().flatten()).collect::<Vec<_>>();
    for k in 0..peaks.len() {
        let before = (k > 0).then(|| (peaks[k - 1].retention_min, peaks[k - 1].width_half_min));
        let after = peaks.get(k + 1).map(|q| (q.retention_min, q.width_half_min));
        let touches = k > 0 && peaks[k - 1].end_min == peaks[k].start_min || peaks.get(k + 1).is_some_and(|q| q.start_min == peaks[k].end_min);
        let p = &mut peaks[k];
        p.area_percent = if total > 0.0 { p.area.max(0.0) / total * 100.0 } else { 0.0 };
        p.retention_factor = void_min.filter(|t| *t > 0.0).map(|t| (p.retention_min - t) / t);
        p.resolution = before.and_then(|(t, w)| Some(1.18 * (p.retention_min - t) / (w? + p.width_half_min?)));
        // Ph. Eur. 2.2.46 asks for 20 widths and allows 5. Shorter ones serve crowded runs and are reported as such.
        let noise_by = |busy: &[(f64, f64)]| p.width_half_min.and_then(|w| [20.0, 10.0, 5.0, 3.0, 2.0].iter().find_map(|m| quiet_noise(sig, busy, p.retention_min, m * w, (15.0 + m / 2.0) * w).map(|(h, span)| (h, *m, span))));
        // Where bumps leave no quiet stretch at all, those far smaller than this peak are its noise.
        let noise = noise_by(&busy).or_else(|| noise_by(&tall_spans(p.height)));
        // A computed or heavily filtered trace has no noise worth dividing by.
        p.signal_to_noise = noise.filter(|(h, ..)| *h > 0.0 && *h > 1e-7 * p.height.abs()).map(|(h, ..)| 2.0 * p.height / h);
        p.noise_widths = noise.map(|(_, m, _)| m);
        p.noise_span = noise.map(|(.., span)| span);
        if let Some(r) = p.signal_to_noise.filter(|r| *r < DETECTED && *r > 0.0) {
            p.warnings.push(format!("Only {} times above the noise beside it. Below {DETECTED} it may be nothing", short(r)));
        }
        if p.width_half_min.is_some_and(|w| w / sig.step_min < 6.0) {
            p.warnings.push("Too few points across this peak for a dependable area".into());
        }
        // Next to peaks of its own size, that is. Specks of noise are always narrower.
        let mut beside: Vec<f64> = sizes.iter().enumerate().filter(|(j, s)| *j != k && s.1 >= 0.1 * p.height).filter_map(|(_, s)| Some(s.2? * usual.at(p.retention_min) / usual.at(s.0))).collect();
        beside.sort_by(f64::total_cmp);
        if p.width_half_min.zip(beside.get(beside.len() / 2)).is_some_and(|(w, b)| w > 12.0 * b) {
            p.warnings.push("Far wider than the other peaks in this run. It may be the solvent or the baseline and not a peak".into());
        }
        if sig.gaps.iter().any(|g| g[1] > p.start_min && g[0] < p.end_min) {
            p.warnings.push("Points are missing under this peak, so its area is partly a guess".into());
        }
        if let Some(middle) = flat_top(sig, p, fast) {
            // Any point of the flat stretch can be the highest by chance, so the middle stands for the top.
            // Nothing measured from the top down holds here.
            p.retention_min = middle;
            (p.tailing, p.asymmetry) = (None, None);
            p.warnings.push("Flat top. The detector was probably saturated, so the true peak is larger".into());
        }
        if let Some((min, part, front)) = beyond(sig, p, &spans, fast) {
            let (side, what) = if front { ("before this peak begins", "front") } else { ("after this peak ends", "tail") };
            p.warnings.push(format!("The trace keeps falling for {} {along} {side}. If that is its slow {what}, its area is {} larger", short(min), percent(part)));
        }
        if p.retention_min < 0.0 {
            p.warnings.push("Before the injection, so it does not come from this sample".into());
        }
        if in_dip(sig, p, fast) {
            p.warnings.push("Baseline starts or ends inside a negative dip, so do not rely on this area".into());
        }
        if p.area <= 0.0 || p.height <= 0.0 {
            p.warnings.push("Nothing above the baseline here, so the baseline is in the wrong place".into());
        }
        let apart = |q: Option<(f64, Option<f64>)>| q.and_then(|(t, w)| Some(1.18 * (p.retention_min - t).abs() / (w? + p.width_half_min?)));
        let (left, right) = (apart(before), apart(after));
        let shallow = p.peak_to_valley.filter(|r| *r < 1.0 / DEEP_VALLEY && p.kind.contains('V'));
        match shallow {
            Some(r) if p.width_half_min.is_none() => p.warnings.push(format!("Hardly separated: the valley beside it is {:.0}% of its height. Its area is a rough guess and its width cannot be measured", 100.0 / r)),
            Some(r) => p.warnings.push(format!("Cut at a valley that is {:.0}% of its height, so part of its area may belong to its neighbour", 100.0 / r)),
            None => {
                let worst = left.unwrap_or(f64::MAX).min(right.unwrap_or(f64::MAX));
                if worst < 1.5 {
                    p.warnings.push(format!("Not fully separated from the peak {}", if left == Some(worst) { "before it" } else { "after it" }));
                } else if touches && p.width_half_min.is_none() {
                    p.warnings.push("Merged with its neighbour, so its width cannot be measured".into());
                }
            }
        }
        let base = |t: f64| p.baseline[0] + (p.baseline[1] - p.baseline[0]) * (t - p.start_min) / (p.end_min - p.start_min).max(f64::MIN_POSITIVE);
        let share = |t: f64| (sig.values[index(sig, t)] - base(t)) / p.height;
        p.shoulders.retain(|t| share(*t) > 0.005);
        if !p.shoulders.is_empty() {
            let mut tallest = p.shoulders.clone();
            tallest.sort_by(|a, b| share(*b).total_cmp(&share(*a)));
            tallest.truncate(3);
            tallest.sort_by(f64::total_cmp);
            let mut each: Vec<String> = tallest.iter().map(|&t| format!("{t:.3} {along} ({} of its height)", percent(share(t)))).collect();
            let slow = if p.shoulders.iter().any(|t| *t > p.retention_min) { "A second peak may be hidden there, or this one tails slowly" } else { "A second peak is probably hidden there" };
            let (what, more) = (if each.len() == 1 { "is a shoulder" } else { "are shoulders" }, p.shoulders.len() - each.len());
            let last = if more > 0 { format!("{more} more") } else { each.pop().unwrap_or_default() };
            let first = each.join(", ");
            p.warnings.push(format!("There {what} at {first}{}{last}. {slow}", if first.is_empty() { "" } else { " and " }));
        }
    }
}

/// Peak-to-peak noise in the nearest quiet stretch, after removing its slope, and where that is.
fn quiet_noise(sig: &Signal, spans: &[(f64, f64)], at: f64, len_min: f64, reach_min: f64) -> Option<(f64, [f64; 2])> {
    let n = sig.values.len();
    if n < 60 {
        return None;
    }
    let len = ((len_min / sig.step_min) as usize).clamp(20, n / 3);
    let mut best: Option<(f64, usize)> = None;
    let step = (len / 4).max(1);
    // Only stretches within reach can be chosen, so start at the first of those.
    let first = index(sig, at - reach_min).saturating_sub(len) / step;
    for a in (first * step..n.saturating_sub(len)).step_by(step) {
        let (x, y) = (sig.time(a), sig.time(a + len));
        if x > at + reach_min {
            break;
        }
        if spans.iter().any(|s| s.0 < y && s.1 > x) {
            continue;
        }
        let far = ((x + y) / 2.0 - at).abs();
        if far <= reach_min && best.map_or(true, |b| far < b.0) {
            best = Some((far, a));
        }
    }
    let from = best?.1;
    let part = &sig.values[from..from + len];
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
    // A stretch that is flat to the last digit has no noise. That is something else than no stretch.
    Some(((hi - lo).max(0.0), [sig.time(from), sig.time(from + len - 1)]))
}

/// The middle of the flat stretch at the top, when there is one. A round top stays near its highest
/// point only briefly. A detector at its limit stays there.
fn flat_top(sig: &Signal, p: &Peak, noise: f64) -> Option<f64> {
    let width = p.width_half_min.filter(|_| p.height > 0.0)?;
    let (a, b) = (index(sig, p.start_min), index(sig, p.end_min));
    let base = |i: usize| p.baseline[0] + (p.baseline[1] - p.baseline[0]) * (i - a) as f64 / (b - a).max(1) as f64;
    // Noise never gives the same highest reading many times in a row. A detector at its limit does,
    // however low that limit lies.
    let most = sig.values[a..=b].iter().copied().fold(f64::MIN, f64::max);
    let (mut run, mut longest) = (0, (0, a));
    for i in a..=b {
        run = if sig.values[i] == most { run + 1 } else { 0 };
        longest = longest.max((run, i));
    }
    let same = 5.0 + 2.5 * width * (4.0 * grain(&sig.values) / p.height).sqrt() / sig.step_min;
    if longest.0 as f64 > same {
        return Some(sig.time(longest.1) - (longest.0 - 1) as f64 / 2.0 * sig.step_min);
    }
    let depth = (0.01 * p.height).max(5.0 * noise);
    if depth > 0.2 * p.height {
        return None;
    }
    let max = (a..=b).map(|i| sig.values[i] - base(i)).fold(f64::MIN, f64::max);
    let high = |i: &usize| sig.values[*i] - base(*i) >= max - depth;
    let top = index(sig, p.retention_min).clamp(a, b);
    let (after, before) = ((top..=b).take_while(high).count(), (a..top).rev().take_while(high).count());
    let long = after + before;
    // For a Gaussian the stretch within `depth` of the top is 1.2 widths times the root of depth over height.
    let round = 1.2 * width * (depth / p.height).sqrt() / sig.step_min;
    (long >= 5 && long as f64 > 1.9 * round).then(|| sig.time(top) + (after as f64 - 1.0 - before as f64) / 2.0 * sig.step_min)
}

/// How long the trace keeps falling beyond one end of a peak before it levels out, what part of the
/// peak's area lies there, and whether that is its front. A front or tail that is slow enough looks
/// like drift, and drift is what a peak is measured from. Drift does not level out, though, and a
/// broad hump falls away on both sides.
fn beyond(sig: &Signal, p: &Peak, spans: &[(f64, f64, f64)], noise: f64) -> Option<(f64, f64, bool)> {
    let wide = 2.0 * p.width_half_min.filter(|w| *w > 0.0 && p.height > 0.0 && p.area > 0.0)?;
    let len = ((wide / sig.step_min) as usize).max(8);
    let (a, b) = (index(sig, p.start_min), index(sig, p.end_min));
    // The mean of one stretch after another, going away from the peak, up to the next one.
    let levels = |front: bool| -> Vec<f64> {
        let limit = if front {
            spans.iter().filter(|s| s.1 <= p.start_min).map(|s| index(sig, s.1)).max().unwrap_or(0)
        } else {
            spans.iter().filter(|s| s.0 >= p.end_min).map(|s| index(sig, s.0)).min().unwrap_or(sig.values.len() - 1)
        };
        let room = if front { a.saturating_sub(limit) } else { limit.saturating_sub(b) };
        (0..(room / len).min(60)).map(|k| {
            let from = if front { a - (k + 1) * len } else { b + k * len };
            sig.values[from..from + len].iter().sum::<f64>() / len as f64
        }).collect()
    };
    let sure = 3.0 * noise * (2.0 / len as f64).sqrt();
    let fall = |front: bool| -> Option<(usize, f64, f64)> {
        let v = levels(front);
        // It has to level out, and stay level for a while.
        let far = v.get(v.len().checked_sub(10)?..)?;
        let (one, two) = (far[..5].iter().sum::<f64>() / 5.0, far[5..].iter().sum::<f64>() / 5.0);
        let floor = (one + two) / 2.0;
        let k = v.iter().take_while(|l| **l - floor > sure.max(0.05 * (v[0] - floor))).count();
        // It falls all the way, fast at first and then ever more slowly, as a front or a tail does.
        let falls = v[..k].windows(2).all(|w| w[0] - w[1] > -sure);
        if (one - two).abs() > sure || k < 3 || k + 10 > v.len() || !falls || v[k / 2] - floor > 0.42 * (v[0] - floor) {
            return None;
        }
        Some((k, p.baseline[usize::from(!front)] - floor, v[..k].iter().map(|l| l - floor).sum::<f64>() * len as f64 * sig.step_min * sig.area_factor()))
    };
    [true, false].into_iter().find_map(|front| {
        let (k, drop, area) = fall(front)?;
        // On the way down from a taller peak the trace falls on one side and rises on the other.
        let other = levels(!front).first().map_or(0.0, |v| (p.baseline[usize::from(front)] - v).abs());
        // The slope of the baseline carries what lies under the peak as well.
        let under = drop / 2.0 * (p.end_min - p.start_min) * sig.area_factor();
        let part = (area + under) / p.area;
        (drop > 5.0 * sure && other < 0.3 * drop && part > 0.03).then(|| (k as f64 * len as f64 * sig.step_min, part, front))
    })
}

fn in_dip(sig: &Signal, p: &Peak, noise: f64) -> bool {
    let near = |t: f64| {
        let mut v = sig.values[index(sig, t - 2.0)..=index(sig, t + 2.0)].to_vec();
        let mid = v.len() / 2;
        *v.select_nth_unstable_by(mid, f64::total_cmp).1
    };
    let limit = (0.25 * p.height).max(20.0 * noise);
    p.baseline[0] < near(p.start_min) - limit || p.baseline[1] < near(p.end_min) - limit
}

/// Noise as a standard deviation. A trace in whole numbers is at least as noisy as its rounding.
pub fn noise(y: &[f64]) -> f64 {
    jitter(y).max(grain(y))
}

/// Noise from second differences, so drift and peaks barely count.
fn jitter(y: &[f64]) -> f64 {
    noise_of(y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).collect())
}

fn noise_of(mut d: Vec<f64>) -> f64 {
    if d.is_empty() {
        return 0.0;
    }
    let mid = d.len() / 2;
    let m = *d.select_nth_unstable_by(mid, f64::total_cmp).1;
    m / 0.674_489_750_2 / 6f64.sqrt()
}

/// The least noise to assume. A computed or heavily filtered trace can have none at all, and then
/// every slope would count as a rise and one peak would take the whole run. So it gets a millionth
/// of its range. A trace with noise of its own does not need that, and one solvent peak a billion
/// counts high would drown everything else in it.
fn least_noise(y: &[f64]) -> f64 {
    let grain = grain(y);
    if grain > 0.0 {
        return grain;
    }
    let (top, bottom) = y.iter().fold((f64::MIN, f64::MAX), |(a, b), v| (a.max(*v), b.min(*v)));
    let assumed = 1e-6 * (top - bottom);
    // Real noise is as rough in its fourth differences as in its second. A smooth curve is not.
    if jitter(y) < assumed && rough_of(y) > 0.4 * jitter(y) { 0.0 } else { assumed }
}

/// Noise of a trace that comes in whole steps, such as counts, and 0 where there are no steps to be
/// seen. Rounding alone moves every value by the step over the root of twelve. Noise of less than a
/// step moves only some values and by a whole step. Half of the differences are then 0 and say
/// nothing, so it is measured by squares, in the calmer half of the run.
fn grain(y: &[f64]) -> f64 {
    let moves: Vec<f64> = y.windows(2).map(|w| (w[1] - w[0]).abs()).filter(|d| *d > 0.0).collect();
    let step = moves.iter().copied().fold(f64::MAX, f64::min);
    let whole = |d: &&f64| ((*d / step).round() - *d / step).abs() < 0.01;
    if moves.is_empty() || median(moves.clone()) > 50.0 * step || moves.iter().filter(whole).count() < moves.len() * 99 / 100 {
        return 0.0;
    }
    let parts = y.chunks(100).filter(|c| c.len() > 2).map(|c| (c.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).powi(2)).sum::<f64>() / (c.len() - 2) as f64 / 6.0).sqrt()).collect();
    median(parts).max(step / 12f64.sqrt())
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mid = v.len() / 2;
    *v.select_nth_unstable_by(mid, f64::total_cmp).1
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
///
/// The fit at each point needs three sums over its window: the values, and the values times the
/// distance to the centre and its square. Moving the centre by one updates them with a few
/// additions, so the work does not grow with the window.
///
/// The sums start over every half window or so. Between two such places nothing depends on what
/// came before, so away from the ends many of these stretches are worked out side by side.
fn smooth(y: &[f64], half: usize) -> (Vec<f64>, Vec<f64>) {
    let n = y.len();
    let (mut s, mut d) = (vec![0.0; n], vec![0.0; n]);
    let first = one_by_one(y, half, 0, half, &mut s, &mut d);
    let whole = SIDE * (half / 2 + 1);
    let all = n.saturating_sub(half + first) / whole * whole;
    if all > 0 {
        together(&y[first - half..], half, &mut s[first..first + all], &mut d[first..first + all]);
    }
    one_by_one(y, half, first + all, usize::MAX, &mut s, &mut d);
    (s, d)
}

/// Starts at `from` and ends where the sums would start over at or after `until`. Returns that place.
fn one_by_one(y: &[f64], half: usize, from: usize, until: usize, s: &mut [f64], d: &mut [f64]) -> usize {
    let n = y.len();
    let (mut lo, mut hi) = (0, 0);
    let (mut v0, mut v1, mut v2) = (0.0, 0.0, 0.0);
    let mut fresh = from;
    for i in from..n {
        let m = half.min(i).min(n - 1 - i);
        let (a, b) = (i - m, i + m);
        // Starting over twice per window keeps rounding errors from building up, also at the ends
        // where the window shrinks.
        if i == fresh {
            if i >= until {
                return i;
            }
            fresh = i + m / 2 + 1;
            (v0, v1, v2) = (0.0, 0.0, 0.0);
            (lo, hi) = (a, a);
        } else {
            v2 += v0 - 2.0 * v1;
            v1 -= v0;
        }
        for (range, sign) in [(hi..b + 1, 1.0), (lo..a, -1.0)] {
            for k in range {
                let x = k as f64 - i as f64;
                v0 += sign * y[k];
                v1 += sign * x * y[k];
                v2 += sign * x * x * y[k];
            }
        }
        (lo, hi) = (a, b + 1);
        let mf = m as f64;
        let norm = (2.0 * mf - 1.0) * (2.0 * mf + 1.0) * (2.0 * mf + 3.0) / 3.0;
        if m == 0 {
            (s[i], d[i]) = (y[i], 0.0);
        } else {
            s[i] = ((3.0 * mf * mf + 3.0 * mf - 1.0) * v0 - 5.0 * v2) / norm;
            d[i] = v1 / (mf * (mf + 1.0) * (2.0 * mf + 1.0) / 3.0);
        }
    }
    n
}

/// Stretches worked out together.
const SIDE: usize = 8;

/// The same sums for `SIDE` stretches at once, as often as they fit. `y` begins `half` points
/// before the first. Every point takes the same steps as in `one_by_one`, in the same order.
fn together(y: &[f64], half: usize, s: &mut [f64], d: &mut [f64]) {
    type Row = [f64; SIDE];
    let long = half / 2 + 1;
    let mf = half as f64;
    let (top, norm, slope) = (3.0 * mf * mf + 3.0 * mf - 1.0, (2.0 * mf - 1.0) * (2.0 * mf + 1.0) * (2.0 * mf + 3.0) / 3.0, mf * (mf + 1.0) * (2.0 * mf + 1.0) / 3.0);
    for (g, (s, d)) in s.chunks_exact_mut(SIDE * long).zip(d.chunks_exact_mut(SIDE * long)).enumerate() {
        let y: [&[f64]; SIDE] = std::array::from_fn(|j| &y[(g * SIDE + j) * long..][..2 * half + long]);
        let row = |k: usize| -> Row { std::array::from_fn(|j| y[j][k]) };
        let (mut s, mut d) = (s.chunks_exact_mut(long), d.chunks_exact_mut(long));
        let s: [&mut [f64]; SIDE] = std::array::from_fn(|_| s.next().unwrap());
        let d: [&mut [f64]; SIDE] = std::array::from_fn(|_| d.next().unwrap());
        let (mut v0, mut v1, mut v2): (Row, Row, Row) = ([0.0; SIDE], [0.0; SIDE], [0.0; SIDE]);
        for k in 0..=2 * half {
            let (x, r) = (k as f64 - mf, row(k));
            for j in 0..SIDE {
                v0[j] += r[j];
                v1[j] += x * r[j];
                v2[j] += x * x * r[j];
            }
        }
        for t in 0..long {
            if t > 0 {
                let (new, old) = (row(t + 2 * half), row(t - 1));
                for j in 0..SIDE {
                    v2[j] += v0[j] - 2.0 * v1[j];
                    v1[j] -= v0[j];
                    v0[j] += new[j];
                    v1[j] += mf * new[j];
                    v2[j] += mf * mf * new[j];
                    v0[j] -= old[j];
                    v1[j] += (mf + 1.0) * old[j];
                    v2[j] -= (mf + 1.0) * (mf + 1.0) * old[j];
                }
            }
            for j in 0..SIDE {
                s[j][t] = (top * v0[j] - 5.0 * v2[j]) / norm;
                d[j][t] = v1[j] / slope;
            }
        }
    }
}

/// Part of the noise's variance that is left after smoothing.
fn left(half: usize) -> f64 {
    if half == 0 {
        return 1.0;
    }
    let m = half as f64;
    3.0 * (3.0 * m * m + 3.0 * m - 1.0) / ((2.0 * m - 1.0) * (2.0 * m + 1.0) * (2.0 * m + 3.0))
}

/// How much of the noise still counts when a peak has more points than anyone needs to see it. A
/// detector that reads a hundred times a second is noisier from point to point, not blinder.
fn share(half: usize) -> f64 {
    const ENOUGH: f64 = 24.0;
    (ENOUGH / half as f64).sqrt().min(1.0)
}

/// The trace smoothed as far as it allows, point by point. A wide window averages the noise away on
/// flat ground, but it rounds off a front that rises within a few points. So every point takes the
/// widest window that agrees with all the narrower ones, give or take the noise (Lepski's method,
/// Theory Probab. Appl. 35, 1991, 454).
///
/// How much the noise is given grows with the number of points. Among a million of them some stand
/// four or five times the noise away by chance. Those would stay as they are, and a foot that lands on
/// one of them takes its baseline from a single reading.
fn faithful(y: &[f64], wide: &[f64], half: usize, sigma: f64, calm: &[bool]) -> Vec<f64> {
    let mut halves = vec![];
    let mut h = half / 2;
    while h >= 2 {
        halves.push(h);
        h /= 2;
    }
    // From the raw trace up to the widest window.
    let mut steps: Vec<(usize, Vec<f64>)> = vec![(0, y.to_vec())];
    steps.extend(halves.iter().rev().map(|&h| (h, smooth(y, h).0)));
    steps.push((half, wide.to_vec()));
    // Noise that is not white from point to point differs by more than theory says. The calm
    // stretches show by how much. They are the same for every pair, so they are picked only once.
    let still: Vec<Vec<f64>> = steps.iter().map(|(_, s)| pick(s.iter().copied(), calm, 1)).collect();
    let far = (2.0 * libm::log(y.len() as f64)).sqrt().max(4.0);
    let mut most = vec![];
    for k in 1..steps.len() {
        for g in 0..k {
            let seen: Vec<f64> = still[k].iter().zip(&still[g]).map(|(a, b)| a - b).collect();
            let spread = if seen.len() > 100 { spread(&seen) } else { 0.0 };
            most.push(far * spread.max(sigma * (left(steps[g].0) - left(steps[k].0)).max(0.0).sqrt()));
        }
    }
    // A few points at a time, so that all their smoothings stay close at hand.
    const FEW: usize = 512;
    let mut out = y.to_vec();
    for (part, out) in out.chunks_mut(FEW).enumerate() {
        let near = part * FEW..part * FEW + out.len();
        let mut most = most.iter();
        let mut open = [u64::MAX; FEW];
        for k in 1..steps.len() {
            let s = &steps[k].1[near.clone()];
            for (t, most) in steps[..k].iter().zip(&mut most) {
                for ((o, s), t) in open.iter_mut().zip(s).zip(&t.1[near.clone()]) {
                    *o &= if (s - t).abs() <= *most { u64::MAX } else { 0 };
                }
            }
            for ((out, o), s) in out.iter_mut().zip(&open).zip(s) {
                *out = if *o != 0 { *s } else { *out };
            }
        }
    }
    out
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
            // A rise ends this peak where it is steep enough to start the next one. Lesser ripples on
            // the way down belong to the way down.
            if d[end] > low && d[(end + 1).min(n - 1)] > low {
                let rise = (end..n).take_while(|&k| d[k] > low).count();
                if d[end..end + rise].windows(3).any(|w| w.iter().all(|v| *v > up)) {
                    break;
                }
            }
            calm = if d[end] > -low { calm + 1 } else { 0 };
            if calm >= quiet {
                // A detector at its limit draws a flat top with sharp corners. That is no end if the
                // trace comes back down from it soon.
                let steepest = d[start..=apex].iter().fold(0.0f64, |m, v| m.max(*v));
                let corner = |range: std::ops::Range<usize>| d[range].iter().fold(0.0f64, |m, v| m.max(v.abs())) > 0.5 * steepest;
                let gone = |to: usize| -d[apex + 1..=to].iter().sum::<f64>() / d[start..=apex].iter().sum::<f64>();
                let soon = (apex + 4 * (apex - start)).min(n - 1);
                if gone(end).abs() < 0.01 && gone(soon) > 0.7 && corner(apex.saturating_sub(quiet).max(start)..apex) {
                    if let Some(k) = (end..soon).find(|&k| d[k] < -up).filter(|&k| corner(k..(k + quiet).min(n))) {
                        (end, calm) = (k, 0);
                        continue;
                    }
                }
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

/// What counts as a rise, learned from the trace itself.
#[derive(Clone, Copy)]
struct Limits {
    /// Noise as a standard deviation.
    sigma: f64,
    /// The same for the smoothed trace, slow wander included.
    sway: f64,
    /// Slope per point that starts a peak.
    up: f64,
    /// Height that stands clear of noise and baseline wander.
    clear: f64,
}

/// Values where the whole stretch of `len` points after them is calm.
fn pick(v: impl Iterator<Item = f64>, calm: &[bool], len: usize) -> Vec<f64> {
    let mut v: Vec<f64> = v.collect();
    // Calm points come in long runs, and a run moves up in one go.
    let (mut from, mut kept) = (0, 0);
    for run in calm.chunk_by(|a, b| a == b) {
        let to = from + run.len();
        // A stretch cut short by the end of the trace counts too.
        let end = if to == calm.len() { v.len() } else { v.len().min((to + 1).saturating_sub(len)) };
        if run[0] && from < end {
            v.copy_within(from..end, kept);
            kept += end - from;
        }
        from = to;
    }
    v.truncate(kept);
    v
}

/// Sum of squares behind the slope of a smoothing window, which sets how much noise is left in it.
fn squares(half: usize) -> f64 {
    let h = half as f64;
    h * (h + 1.0) * (2.0 * h + 1.0) / 3.0
}

/// The slow course of the baseline, for traces that ride on a solvent gradient. It is as stiff as
/// the calm trace allows: a stiffer curve averages over more points and so carries less noise.
///
/// Peaks much wider than the rest can look calm in part. What rises and comes down again within
/// some forty peak widths is no baseline, so it is taken out of the calm trace here.
fn course(s: &[f64], calm: &mut [bool], half: usize, sway: f64, clear: f64) -> Vec<f64> {
    let mut fine = knots(s, calm, 8 * half, 3 * half);
    let (near, far) = (opened(&fine, 36.0 * half as f64, 0.0), opened(&fine, 108.0 * half as f64, 0.0));
    let mut k = 0;
    fine.retain(|&(x, v)| {
        k += 1;
        let on_peak = v - near[k - 1] > clear && v - near[k - 1] > 0.6 * (v - far[k - 1]);
        if on_peak {
            let from = x as usize / (8 * half) * (8 * half);
            let to = (from + 8 * half).min(calm.len());
            calm[from..to].fill(false);
        }
        !on_peak
    });
    for m in [64, 32, 16] {
        let base = curve(&knots(s, calm, m * half, 3 * half), s.len());
        let miss = (fine.iter().map(|k| (k.1 - base[k.0 as usize]).powi(2)).sum::<f64>() / fine.len().max(1) as f64).sqrt();
        if miss < 0.8 * sway {
            return base;
        }
    }
    curve(&fine, s.len())
}

/// The highest level that everything within `reach` can hold: narrower bumps are cut off.
///
/// Near the first and last point that window sees one side only, and there a level line would cut
/// off a steady climb too. So where the trace runs straight there, give or take `clear`, it is
/// also held against that slope.
fn opened(knots: &[(f64, f64)], reach: f64, clear: f64) -> Vec<f64> {
    let pass = |v: &[f64], best: fn(f64, f64) -> f64| -> Vec<f64> {
        let (mut a, mut b) = (0, 0);
        knots.iter().map(|k| {
            while knots[a].0 < k.0 - reach { a += 1 }
            while b < knots.len() && knots[b].0 <= k.0 + reach { b += 1 }
            v[a..b].iter().copied().reduce(best).unwrap_or(0.0)
        }).collect()
    };
    let held = |slope: f64| -> Vec<f64> {
        let v: Vec<f64> = knots.iter().map(|k| k.1 - slope * k.0).collect();
        pass(&pass(&v, f64::min), f64::max).iter().zip(knots).map(|(h, k)| h + slope * k.0).collect()
    };
    let mut out = held(0.0);
    for end in [knots.first(), knots.last()].into_iter().flatten() {
        let near = |far: f64| move |k: &(f64, f64)| (k.0 - end.0).abs() <= far;
        let slope = usual_slope(&knots.iter().copied().filter(near(3.0 * reach)).collect::<Vec<_>>());
        let level: Vec<f64> = knots.iter().filter(|k| near(reach)(k)).map(|k| k.1 - slope * k.0).collect();
        if 5.0 * spread(&level) > clear {
            continue;
        }
        let tilted = held(slope);
        for (k, o) in out.iter_mut().enumerate().filter(|(k, _)| near(reach)(&knots[*k])) {
            *o = o.max(tilted[k]);
        }
    }
    out
}

/// The middle one of the slopes between any two knots (Theil and Sen), which a few peaks do not move.
fn usual_slope(knots: &[(f64, f64)]) -> f64 {
    let all: Vec<f64> = (1..knots.len()).flat_map(|b| (0..b).map(move |a| (a, b))).map(|(a, b)| (knots[b].1 - knots[a].1) / (knots[b].0 - knots[a].0)).collect();
    if all.is_empty() { 0.0 } else { middle(all) }
}

/// The middle level of the calm trace in every stretch of `len` points.
fn knots(s: &[f64], calm: &[bool], len: usize, least: usize) -> Vec<(f64, f64)> {
    let n = s.len();
    (0..n).step_by(len).filter_map(|from| {
        let near: Vec<usize> = (from..(from + len).min(n)).filter(|&i| calm[i]).collect();
        (near.len() >= least).then(|| (near[near.len() / 2] as f64, middle(near.iter().map(|&i| s[i]).collect())))
    }).collect()
}

/// A smooth curve through the knots, straight beyond the first and last.
fn curve(knots: &[(f64, f64)], n: usize) -> Vec<f64> {
    if knots.len() < 2 {
        return vec![knots.first().map_or(0.0, |k| k.1); n];
    }
    let steep = |k: usize| (knots[k + 1].1 - knots[k].1) / (knots[k + 1].0 - knots[k].0);
    let last = knots.len() - 1;
    // Slope at each knot, from the straight lines on both sides, the shorter one counting more.
    let slope: Vec<f64> = (0..=last).map(|k| match k {
        0 => steep(0),
        k if k == last => steep(k - 1),
        k => {
            let (l, r) = (knots[k].0 - knots[k - 1].0, knots[k + 1].0 - knots[k].0);
            (steep(k - 1) * r + steep(k) * l) / (l + r)
        }
    }).collect();
    let mut k = 0;
    (0..n).map(|i| {
        let x = i as f64;
        if x <= knots[0].0 {
            return knots[0].1 + slope[0] * (x - knots[0].0);
        }
        if x >= knots[last].0 {
            return knots[last].1 + slope[last] * (x - knots[last].0);
        }
        while knots[k + 1].0 < x {
            k += 1;
        }
        let w = knots[k + 1].0 - knots[k].0;
        let u = (x - knots[k].0) / w;
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * knots[k].1 + (u3 - 2.0 * u2 + u) * w * slope[k] + (3.0 * u2 - 2.0 * u3) * knots[k + 1].1 + (u3 - u2) * w * slope[k + 1]
    }).collect()
}

struct Learned {
    limits: Limits,
    calm: Vec<bool>,
    /// Peaks leave too little calm trace to go by.
    full: bool,
    /// Level of the baseline at every point.
    base: Vec<f64>,
}

/// Learns the limits from the parts of the trace beside the peaks. The peaks have to be known for
/// that, so it starts high, finds the tallest, sets them aside and measures again, until nothing
/// new turns up.
fn learn(y: &[f64], s: &[f64], d: &[f64], half: usize, floor: f64) -> Learned {
    let n = y.len();
    let measure = |calm: &[bool], d: &[f64], s: &[f64], base: &[f64]| {
        let sigma = noise_of(pick(y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()), calm, 3)).max(floor);
        // Real baselines also wander slowly, which fast noise alone does not show.
        let moves = pick(s.windows(2 * half + 1).map(|w| w[2 * half] - w[0]), calm, 2 * half + 1);
        // Too few of them say nothing, and then what was known before stands.
        let wander = if moves.len() < 2 * half { f64::MAX } else { spread(&moves) };
        // Noise that drifts from point to point looks small between neighbours. This is all of it.
        let mut parts: Vec<f64> = (0..n).step_by(8 * half).map(|a| (a..(a + 8 * half).min(n)).filter(|&i| calm[i]).map(|i| y[i] - base[i]).collect::<Vec<_>>()).filter(|p| p.len() > 4 * half).map(|p| spread(&p)).collect();
        let mid = parts.len() / 2;
        let total = if parts.is_empty() { 0.0 } else { *parts.select_nth_unstable_by(mid, f64::total_cmp).1 };
        // Only the part of it that smoothing leaves counts where a peak has many points.
        let (share, slow) = (share(half), (total * total - sigma * sigma).max(0.0));
        let total = (slow + (share * sigma).powi(2)).sqrt();
        Limits { sigma, sway: (sigma / (2.0 * half as f64 / 2.25).sqrt()).max(wander / 2f64.sqrt()), up: (4.0 * sigma / squares(half).sqrt()).max(3.0 * spread(&pick(d.iter().copied(), calm, 1))), clear: (10.0 * share * sigma).max(4.5 * wander).max(5.0 * total) }
    };
    let mut calm = vec![true; n];
    // The first guess at the baseline is what is left after cutting off everything as narrow as a
    // peak. A steady climb comes through that unchanged and is not taken for a peak itself.
    let mut rough = knots(s, &calm, 4 * half, 1);
    let mut now = measure(&calm, d, s, &vec![0.0; n]);
    let cut = opened(&rough, 36.0 * half as f64, now.clear);
    rough.iter_mut().zip(cut).for_each(|(k, v)| k.1 = v);
    let mut base = curve(&rough, n);
    let (mut level, mut flat) = without(d, s, &base);
    let mut full = false;
    let (mut before, mut waits) = (vec![], 0);
    for _ in 0..16 {
        let mut next = vec![true; n];
        for sign in [1.0, -1.0] {
            let turned = |v: &[f64]| v.iter().map(|v| sign * v).collect::<Vec<f64>>();
            let (m, flat, steep) = (turned(&level), turned(&flat), turned(d));
            for p in walk(&m, now.up, now.up / 3.0, half) {
                if flat[p.apex] - flat[p.start].min(flat[p.end]) >= now.clear && both_ways(&steep, &flat, &base, p, now.up) {
                    let p = if sign > 0.0 { feet(&m, &flat, grounded(d, &m, p, now.up), 6.0 * now.sigma / squares(half).sqrt()) } else { p };
                    next[p.start..=p.end].fill(false);
                }
            }
        }
        calm = next;
        let left = calm.iter().filter(|c| **c).count();
        let fast = 4.0 * now.sigma / squares(half).sqrt();
        if left < (6 * half).max(n / 50) {
            now = Limits { up: fast, clear: 10.0 * share(half) * now.sigma, sway: now.sigma / (2.0 * half as f64 / 2.25).sqrt(), ..now };
            full = true;
            break;
        }
        if left < n {
            base = course(s, &mut calm, half, now.sway, now.clear);
            (level, flat) = without(d, s, &base);
        }
        // On a real column the baseline itself carries many small bumps. Once these cover a good part
        // of the run and are a tiny share of what stands above it, looking closer only turns the
        // baseline into peaks. They then belong to the unrest that the limits allow for.
        if (left as f64) < 0.75 * n as f64 {
            let mut tall = flat.clone();
            let tall = *tall.select_nth_unstable_by(n - 1 - n / 50, f64::total_cmp).1;
            if now.clear < 0.001 * tall && now.up > 10.0 * fast {
                break;
            }
        }
        let limits = measure(&calm, &level, &flat, &base);
        let better = Limits { sigma: limits.sigma.min(now.sigma), sway: limits.sway.min(now.sway), up: limits.up.min(now.up), clear: limits.clear.min(now.clear) };
        if better.up <= 0.95 * now.up || better.clear <= 0.95 * now.clear {
            (now, before) = (better, calm.clone());
            continue;
        }
        // A better baseline shows where peaks on a slope really end, which gives a better baseline.
        // In a run full of peaks that never comes to rest, so there is a limit to it.
        let moved = calm.iter().zip(&before).filter(|(a, b)| a != b).count();
        if moved > n / 100 && waits < 4 {
            (now, before, waits) = (better, calm.clone(), waits + 1);
            continue;
        }
        // Settled. But peaks that fill a run evenly look normal and hide themselves. Then the
        // trace slopes far more than its noise explains, even where it seems calm.
        let mut local: Vec<f64> = (0..n).step_by(10 * half).map(|a| (a..(a + 10 * half).min(n)).filter(|&i| calm[i]).map(|i| level[i]).collect::<Vec<_>>()).filter(|c| c.len() > 5 * half).map(|c| spread(&c)).collect();
        let mid = local.len() / 2;
        if local.is_empty() || *local.select_nth_unstable_by(mid, f64::total_cmp).1 < 4.0 * fast {
            break;
        }
        now = Limits { up: (now.up / 2.0).max(fast), clear: (now.clear / 2.0).max(10.0 * share(half) * now.sigma), sway: now.sway / 2.0, ..now };
    }
    Learned { limits: now, calm, full, base }
}

/// The slopes and the smoothed trace with the baseline taken out.
fn without(d: &[f64], s: &[f64], base: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = d.len();
    let level = (0..n).map(|i| { let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1)); d[i] - (base[b] - base[a]) / (b - a).max(1) as f64 }).collect();
    (level, s.iter().zip(base).map(|(v, b)| v - b).collect())
}

/// The trace beside the peaks, with the baseline taken out.
struct Quiet<'a> {
    /// Raw and smoothed.
    raw: &'a [f64],
    smooth: &'a [f64],
    /// Points that belong to a peak.
    taken: &'a [bool],
    half: usize,
    /// How much the smoothed trace moves about when nothing is there.
    sway: f64,
}

impl Quiet<'_> {
    /// Up to `len` free points going one way from `at`, no further than twice that.
    fn near(&self, at: usize, up: bool, len: usize) -> Vec<usize> {
        let free = |i: &usize| !self.taken[*i];
        if up { (at + 1..(at + 2 * len).min(self.raw.len())).filter(free).take(len).collect() } else { (at.saturating_sub(2 * len)..at).rev().filter(free).take(len).collect() }
    }

    /// Follows a tail from the edge of a peak down to where the trace settles further on.
    fn settle(&self, edge: usize, up: bool, limit: usize) -> usize {
        let beyond: Vec<f64> = self.near(edge, up, 24 * self.half).into_iter().skip(4 * self.half).map(|i| self.raw[i]).collect();
        if beyond.len() < 6 * self.half {
            return edge;
        }
        let ground = middle(beyond);
        if self.smooth[edge] - ground < 2.5 * self.sway {
            return edge;
        }
        // A tail only flattens. Ground that falls away faster further on is the side of something broader.
        let last = self.smooth.len() - 1;
        let fall = |at: usize| self.smooth[at] - self.smooth[if up { (at + self.half).min(last) } else { at.saturating_sub(self.half) }];
        let further = if up { (edge + 4 * self.half).min(last) } else { edge.saturating_sub(4 * self.half) };
        if fall(further) > 0.85 * fall(edge) + self.sway {
            return edge;
        }
        let mut at = edge;
        while at != limit && at.abs_diff(edge) < 12 * self.half && self.smooth[at] > ground + self.sway {
            at = if up { at + 1 } else { at - 1 };
        }
        at
    }

    /// Baseline levels under both ends of a stretch. They rest on the quiet trace outside it, as
    /// far out as that stays in line, because an average over many points is steadier than two.
    fn rest(&self, a: usize, b: usize) -> (f64, f64) {
        let plain = (self.smooth[a], self.smooth[b]);
        for m in [40, 28, 20, 14, 10, 7, 5, 3, 2] {
            let (l, r) = (self.near(a, false, m * self.half), self.near(b, true, m * self.half));
            if l.len() < self.half || r.len() < self.half {
                break;
            }
            let count = (l.len() + r.len()) as f64;
            let all = || l.iter().chain(&r).copied();
            let (mx, my) = all().fold((0.0, 0.0), |(p, q), i| (p + i as f64 / count, q + self.raw[i] / count));
            let (xy, xx) = all().fold((0.0, 0.0), |(p, q), i| (p + (i as f64 - mx) * (self.raw[i] - my), q + (i as f64 - mx).powi(2)));
            let line = |i: usize| my + xy / xx * (i as f64 - mx);
            let inline = |part: &[usize]| (part.iter().map(|&i| self.raw[i] - line(i)).sum::<f64>() / part.len() as f64).abs() < 2.0 * self.sway * (2.0 * self.half as f64 / part.len() as f64).sqrt().min(1.0);
            let straight = [&l, &r].iter().all(|side| { let (near, far) = side.split_at(side.len() / 2); inline(near) && inline(far) });
            if straight && (line(a) - plain.0).abs() < 3.0 * self.sway && (line(b) - plain.1).abs() < 3.0 * self.sway {
                return (line(a), line(b));
            }
        }
        plain
    }
}

fn middle(mut v: Vec<f64>) -> f64 {
    let mid = v.len() / 2;
    *v.select_nth_unstable_by(mid, f64::total_cmp).1
}

/// Places where one side of a peak eases off and then steepens again, because something else lies
/// there, and how far on it is steepest. Changes in slope below `least`, or below this `part` of the
/// steepest slope, do not count.
fn shoulders(d: &[f64], p: Span, least: f64, part: f64) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    for (side, sign) in [((p.apex..=p.end).collect::<Vec<_>>(), 1.0), ((p.start..=p.apex).rev().collect(), -1.0)] {
        // Seen from the top, the slope of a single peak drops to its steepest and then only recovers.
        let v = |i: usize| (sign * d[i]).min(0.0);
        let step = least.max(part * -side.iter().map(|&i| v(i)).fold(0.0, f64::min));
        let (mut low, mut high, mut at, mut eased, mut open) = (0.0f64, f64::MIN, p.apex, false, false);
        for &i in &side {
            if !eased {
                if v(i) < low {
                    low = v(i);
                    if let Some(last) = out.last_mut().filter(|_| open) {
                        last.1 = i.abs_diff(last.0);
                    }
                }
                if v(i) > low + step {
                    (eased, high, at) = (true, v(i), i);
                }
            } else if v(i) > high {
                (high, at) = (v(i), i);
            } else if v(i) < high - step {
                out.push((at, i.abs_diff(at)));
                (eased, low, open) = (false, v(i), true);
            }
        }
    }
    out.sort();
    out
}

/// Places where the side of a peak bends outwards. The logarithm of one peak, tailing or not, only
/// ever bends downwards. That of two peaks bends upwards between them, however small the second is.
/// `z` is the trace over its baseline, `apex` the top, `wide` the width at half height in points.
/// `off` is how far the baseline may be wrong. A side that touches a neighbour counts only high above the valley.
fn bulges(z: &[f64], apex: usize, wide: f64, sigma: f64, off: f64, valley: (f64, f64)) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    for (part, reach) in [(8.0, 3.0), (4.0, 3.0), (4.0, 2.0), (2.0, 2.0)] {
        let (len, gap) = (((wide / part) as usize) | 1, (wide / reach).round() as usize);
        if len < 3 && part < 8.0 || gap < 2 || z.len() < 3 * len {
            continue;
        }
        // Averaging three times keeps one peak one peak: it cannot make a bend that was not there.
        let mut v = z.to_vec();
        for _ in 0..3 {
            v = averaged(&v, len);
        }
        let error = sigma * (0.564 / len as f64).sqrt();
        let height = v[apex];
        for (rising, valley) in [(true, valley.0), (false, valley.1)] {
            let least = (0.01 * height).max(8.0 * error).max(4.0 * off).max(10.0 * valley);
            let side: Vec<usize> = if rising { (gap..=apex.saturating_sub(gap)).rev().collect() } else { (apex + gap..z.len().saturating_sub(gap)).collect() };
            let mut best: Option<(f64, usize)> = None;
            for i in side {
                let (near, far) = if rising { (v[i + gap], v[i - gap]) } else { (v[i - gap], v[i + gap]) };
                if far < least {
                    break;
                }
                let bend = libm::log(near * far / (v[i] * v[i]));
                let doubt = error * (1.0 / (near * near) + 4.0 / (v[i] * v[i]) + 1.0 / (far * far)).sqrt();
                let shift = off * (1.0 / near + 1.0 / far - 2.0 / v[i]).max(0.0);
                let clear = bend - shift - 6.0 * doubt;
                // The one nearest the top matters most.
                match best {
                    Some(b) if clear <= b.0 => break,
                    None if clear <= 0.1 * (2.355 / reach).powi(2) => {}
                    _ => best = Some((clear, i)),
                }
            }
            if let Some((_, i)) = best.filter(|b| out.iter().all(|o| (*o < apex) != (b.1 < apex))) {
                out.push(i);
            }
        }
    }
    out.sort();
    out
}

/// Each point becomes the average of the `len` points around it.
fn averaged(v: &[f64], len: usize) -> Vec<f64> {
    let half = len / 2;
    let mut sums = vec![0.0; v.len() + 1];
    v.iter().enumerate().for_each(|(i, x)| sums[i + 1] = sums[i] + x);
    (0..v.len()).map(|i| { let k = half.min(i).min(v.len() - 1 - i); (sums[i + k + 1] - sums[i - k]) / (2 * k + 1) as f64 }).collect()
}

/// A step in the baseline only ever goes one way. A peak goes up and comes down again: its sides are
/// steeper than the ground at both feet, one upwards and one downwards. That only needs asking where
/// the baseline moves under the peak.
fn both_ways(steep: &[f64], z: &[f64], base: &[f64], p: Span, up: f64) -> bool {
    let ends = |v: &[f64]| v.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let (deep, high) = ends(&base[p.start..=p.end]);
    if high - deep <= 0.25 * (z[p.apex] - z[p.start].min(z[p.end])) {
        return true;
    }
    let (l, r) = (steep[p.start], steep[p.end]);
    let (top, low) = (ends(&steep[p.start..=p.apex]).1, ends(&steep[p.apex..=p.end]).0);
    let least = (0.1 * (top - low)).max(up);
    top > l.max(r) + least && low < l.min(r) - least
}

/// On a climbing baseline the course is never known exactly, and what is left of the climb looks
/// like a long foot. A foot ends where its own slope is small beside the slope of the ground.
fn grounded(steep: &[f64], d: &[f64], p: Span, up: f64) -> Span {
    let foot = |side: Vec<usize>, sign: f64| {
        let steepest = side.iter().copied().max_by(|a, b| (sign * d[*a]).total_cmp(&(sign * d[*b])))?;
        side.into_iter().skip_while(|i| *i != steepest).find(|&i| Some(0.2 * (steep[i] - d[i]).abs()).is_some_and(|least| least > up && sign * d[i] < least))
    };
    Span { start: foot((p.start..=p.apex).rev().collect(), 1.0).unwrap_or(p.start), apex: p.apex, end: foot((p.apex..=p.end).collect(), -1.0).unwrap_or(p.end) }
}

/// Pulls the ends of a peak in to its own feet where something much broader lies under it.
fn feet(d: &[f64], z: &[f64], p: Span, least: f64) -> Span {
    let mut out = p;
    for (at, reach) in shoulders(d, p, least, 0.0) {
        let middle = (z[p.apex] + z[at]) / 2.0;
        let wide = (0..p.apex - p.start).take_while(|k| z[p.apex - k] > middle).count().min((0..p.end - p.apex).take_while(|k| z[p.apex + k] > middle).count());
        // The part above the foot has to be a peak in its own right, not the tip of one.
        if reach <= 3 * wide || z[p.apex] - z[at] < 0.25 * z[p.apex] {
            continue;
        }
        if at < p.apex { out.start = out.start.max(at) } else { out.end = out.end.min(at) }
    }
    // With one foot known, the other side ends where its own steep part does.
    let settle = |side: Vec<usize>, sign: f64| {
        let steepest = side.iter().copied().min_by(|a, b| (sign * d[*a]).total_cmp(&(sign * d[*b])))?;
        side.into_iter().skip_while(|i| *i != steepest).find(|i| sign * d[*i] > 0.05 * sign * d[steepest])
    };
    if out.start > p.start && out.end == p.end {
        out.end = settle((p.apex..=p.end).collect(), 1.0).unwrap_or(p.end);
    } else if out.end < p.end && out.start == p.start {
        out.start = settle((p.start..=p.apex).rev().collect(), -1.0).unwrap_or(p.start);
    }
    out
}

/// One search of the whole trace for peaks of about this width at half height, and no lower than
/// `least`.
fn integrate(sig: &Signal, set: &Settings, width: f64, least: f64) -> Found {
    let y = &sig.values;
    let n = y.len();
    let half = half_window(sig, width);
    if n < 4 * half {
        return Found { peak_width_min: width, ..Found::default() };
    }
    let floor = least_noise(y);
    let (mut s, d) = smooth(y, half);
    let (plain, steep) = (s.clone(), d.clone());
    let Learned { limits: Limits { sigma, sway, up: auto, clear }, calm, full, base } = learn(y, &s, &d, half, floor);
    let clear = clear.max(least);
    // Peaks are looked for with the baseline taken out. They are measured on the trace as it is.
    let (mut d, mut z) = without(&d, &s, &base);
    let up = set.slope.map(|v| v * sig.step_min).unwrap_or(auto).max(f64::MIN_POSITIVE);
    let low = up / 3.0;
    let min_height = set.min_height.unwrap_or(clear);
    let mut notes = vec![];
    if full && set.min_height.is_none() && set.slope.is_none() {
        notes.push(format!("Peaks fill this whole run, so there is no quiet stretch to judge the baseline by. Peaks lower than {} {} may be missing", short(clear), sig.units));
    }
    let mut unquiet = vec![];
    // The same search on the trace and on its mirror image, which turns dips into peaks.
    // Steady drift is not a disturbance: the noise is measured after taking it out.
    let mut disturbed = |d: &[f64], up: f64, quiet: usize| {
        let mut sorted = d.to_vec();
        let drift = *sorted.select_nth_unstable_by(n / 2, f64::total_cmp).1;
        for sign in [1.0, -1.0] {
            let d: Vec<f64> = d.iter().map(|v| sign * (v - drift)).collect();
            unquiet.extend(walk(&d, up, up / 3.0, quiet).iter()
                .filter(|p| sign * (z[p.apex] - z[p.start]) >= clear)
                .map(|p| (sig.time(p.start), sig.time(p.end))));
        }
    };
    disturbed(&d, auto, half);

    let level = sigma * left(half).sqrt();
    let mut spans = walk(&d, up, low, half);
    // A wider pass finds broad humps and follows long tails that look flat up close.
    let wide = (3 * half).min(n / 8);
    if set.slope.is_none() && wide > half {
        let dw = without(&smooth(y, wide).1, &s, &base).0;
        let mut beside = pick(dw.iter().skip(wide).copied(), &calm, 2 * wide);
        if beside.len() < 2 * wide {
            beside = dw.clone();
        }
        let up_wide = 3.0 * spread(&beside).max(sigma / squares(wide).sqrt());
        disturbed(&dw, up_wide, wide);
        for p in walk(&dw, up_wide, up_wide / 3.0, wide) {
            let inside: Vec<usize> = (0..spans.len()).filter(|&k| spans[k].apex >= p.start && spans[k].apex <= p.end).collect();
            match (inside.first(), inside.last()) {
                (Some(&a), Some(&b)) => {
                    let left = if a > 0 { spans[a - 1].end } else { 0 };
                    let right = spans.get(b + 1).map_or(n - 1, |q| q.start);
                    let (from, to) = (spans[a].start, spans[b].end);
                    // A tail adds a little area. Much more than that is something broader
                    // underneath, and that is not this peak's. It is counted from the lower foot:
                    // the line up to a foot still high on the tail hides part of the peak.
                    let most = 1.15 * (z[from..=to].iter().sum::<f64>() - z[from].min(z[to]) * (to - from + 1) as f64).max(0.0);
                    let start = from.min(p.start.max(left));
                    if over(&z, start, to) <= most + 2.0 * level * (to - start) as f64 {
                        spans[a].start = start;
                    }
                    let end = to.max(p.end.min(right));
                    if over(&z, from, end) <= most + 2.0 * level * (end - from) as f64 {
                        spans[b].end = end;
                    }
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
    for p in spans.iter_mut() {
        p.end = trim(&z, p.end, p.apex, 2 * half, level);
        p.start = trim(&z, p.start, p.apex, 2 * half, level);
    }

    // The trace can begin or end on the side of a peak.
    // Its very first and last point have no neighbours to be smoothed with, so they are as noisy as they came.
    let slide = (3.0 * sigma.hypot(level)).max(low * half as f64);
    // The top itself can lie so close to the end that the trace has only just begun to fall.
    let falls = |p: &Span, edge: usize| p.apex.abs_diff(edge) > 2 && s[p.apex] - s[edge] > slide && z[edge] > 0.1 * z[p.apex];
    let cut_start = s[half] - s[0] > slide || spans.first().is_some_and(|p| p.start <= 2 && falls(p, 0));
    let cut_end = s[n - 1 - half] - s[n - 1] > slide || spans.last().is_some_and(|p| p.end + 3 >= n && falls(p, n - 1));
    if s[n - 1] - s[n - 1 - half] > slide && spans.last().is_some_and(|p| p.apex + 3 >= n && s[p.apex] - s[p.start] >= min_height) {
        notes.push(format!("The trace is still rising where it ends, at {:.3} {}. If a peak begins there, it is cut off and was left out", sig.time(n - 1), sig.along()));
        spans.pop();
    }
    if s[0] - s[half] > slide && s[0] - s[..n.min(20 * half)].iter().cloned().fold(f64::MAX, f64::min) >= min_height && set.from_min.is_some() {
        notes.push(format!("The trace is already falling where it starts, at {:.3} {}. If a peak ends there, it is cut off and was left out", sig.time(0), sig.along()));
    }

    let bend = 6.0 * sigma / squares(half).sqrt();
    for p in spans.iter_mut() {
        *p = feet(&d, &z, grounded(&steep, &d, *p, up), bend);
    }

    // The window suits the usual peak of this run. A narrower one on the side of a tall peak is
    // smoothed away by it, so every peak gets a second look through finer windows.
    for finer in [half / 2, half / 4] {
        if set.slope.is_some() || finer < 3 {
            break;
        }
        let (fs, fd) = smooth(y, finer);
        let (fd, fz) = without(&fd, &fs, &base);
        let up = (4.0 * sigma / squares(finer).sqrt()).max(3.0 * spread(&pick(fd.iter().copied(), &calm, 1)));
        // Slow noise that the usual window evens out comes back in a finer one, so it is measured again.
        let wander = spread(&pick(fz.windows(2 * finer + 1).map(|w| w[2 * finer] - w[0]), &calm, 2 * finer + 1));
        let clear = (5.0 * sigma).max(4.5 * wander);
        spans = spans.into_iter().flat_map(|p| {
            let mut parts: Vec<Span> = walk(&fd[p.start..=p.end], up, up / 3.0, finer).into_iter()
                .map(|q| Span { start: q.start + p.start, apex: q.apex + p.start, end: q.end + p.start })
                .filter(|q| fz[q.apex] - fz[q.start].max(fz[q.end]) >= clear)
                .collect();
            if parts.len() < 2 {
                return vec![p];
            }
            for k in 1..parts.len() {
                let low = (parts[k - 1].apex..=parts[k].apex).min_by(|&a, &b| fz[a].total_cmp(&fz[b])).unwrap_or(parts[k].start);
                (parts[k - 1].end, parts[k].start) = (low, low);
            }
            (parts[0].start, parts.last_mut().unwrap().end) = (p.start, p.end);
            for (to, from) in [(&mut s, &fs), (&mut d, &fd), (&mut z, &fz)] {
                to[p.start..=p.end].copy_from_slice(&from[p.start..=p.end]);
            }
            parts
        }).collect();
    }

    // A dip is about as narrow as a peak. Where the trace stays below for longer, the baseline is
    // what runs too high there, and the foot stays where it is.
    let deep = -(0.25 * clear).max(4.0 * sway);
    // With a detector at its limit for much of the run, that limit passes for the ground. What lies
    // below it then are the valleys between peaks, and the trace gets lower than those elsewhere.
    let seen = s.clone();
    let under = |i: usize, depth: f64| sunken(&seen, i, half, depth);
    let dip = |z: &[f64], i: usize| {
        let from = (0..i).rev().find(|&k| z[k] >= -sway).map_or(0, |k| k + 1);
        let to = (i..n).find(|&k| z[k] >= -sway).unwrap_or(n);
        if z[i] >= deep || to - from > 12 * half {
            return false;
        }
        // Its width is judged at half its depth, as that of a peak.
        let lowest = z[from..to].iter().copied().fold(0.0, f64::min);
        to - from <= 6 * half || -lowest > 10.0 * clear && z[from..to].iter().filter(|v| **v < lowest / 2.0).count() <= 6 * half && under(i, -lowest)
    };
    // What rises between two dips and stays below the ground is only the gap between them.
    spans.retain(|p| !(z[p.apex] < deep && z[p.start].max(z[p.end]) < -10.0 * clear && p.end - p.start < 12 * half && under(p.start, -z[p.start]) && under(p.end, -z[p.end])));
    // A peak beside a dip begins where the trace is back at the baseline, not at the bottom.
    for p in spans.iter_mut() {
        if dip(&z, p.start) {
            p.start = (p.start..p.apex).find(|&i| z[i] >= -sway).unwrap_or(p.start);
        }
        if dip(&z, p.end) {
            p.end = (p.apex + 1..=p.end).rev().find(|&i| z[i] >= -sway).unwrap_or(p.end);
        }
    }

    spans.retain(|p| p.start <= 2 && cut_start || p.end + 3 >= n && cut_end || both_ways(&steep, &z, &base, *p, up));

    // Small bumps join the neighbour they touch, or go.
    let mut k = 0;
    while k < spans.len() {
        let p = spans[k];
        let rise = z[p.apex] - z[p.start].max(z[p.end]);
        let cut = p.start <= 2 && cut_start || p.end + 3 >= n && cut_end;
        let tall = z[p.apex] - z[p.start].min(z[p.end]) >= min_height;
        if tall && (cut && p.apex > p.start + 2 && p.apex + 2 < p.end || rise >= min_height.min(3.0 * sigma.max(f64::MIN_POSITIVE))) {
            k += 1;
            continue;
        }
        if k > 0 && spans[k - 1].end == p.start && z[p.start] - z[p.end] > low {
            spans[k - 1].end = p.end;
        } else if k + 1 < spans.len() && spans[k + 1].start == p.end && z[p.end] - z[p.start] > low {
            spans[k + 1].start = p.start;
        }
        spans.remove(k);
    }

    // Too little of a last peak can be there to call it one, and still too much to say nothing.
    if notes.iter().all(|m| !m.starts_with("The trace is still")) && z[n - 1 - half / 2] >= min_height && z[n - 1 - half / 2] > 0.0 && spans.last().is_none_or(|p| p.end + 3 < n) {
        notes.push(format!("The trace is still high above its baseline where it ends, at {:.3} {}. Anything coming out there is cut off and was left out", sig.time(n - 1), sig.along()));
    }

    // From here on it is about levels and areas, not about finding peaks.
    let s = faithful(y, &plain, half, sigma, &calm);
    let z: Vec<f64> = s.iter().zip(&base).map(|(s, b)| s - b).collect();
    // What was too narrow to see before shows now: a dip between the foot of a peak and its front.
    for p in spans.iter_mut() {
        let lowest = |from: usize, to: usize| (from..=to).min_by(|&a, &b| z[a].total_cmp(&z[b])).unwrap_or(from);
        let (l, r) = (lowest(p.start, p.apex), lowest(p.apex, p.end));
        if z[p.start].abs() <= -deep && dip(&z, l) {
            p.start = (l..p.apex).find(|&i| z[i] >= -sway).unwrap_or(p.start);
        }
        if z[p.end].abs() <= -deep && dip(&z, r) {
            p.end = (p.apex + 1..=r).rev().find(|&i| z[i] >= -sway).unwrap_or(p.end);
        }
    }
    // Two peaks with next to nothing between them touch, unless the trace comes down to the ground there.
    for k in 1..spans.len() {
        let (a, b) = (spans[k - 1].end, spans[k].start);
        // On a high tail a little more can lie between them, as long as it stays high.
        let tail = || b - a <= 4 * half && (a..=b).all(|i| z[i] > (5.0 * clear).max(0.5 * z[a].max(z[b])));
        if a < b && (b - a <= half && (a..=b).all(|i| z[i] > 2.0 * sway) || tail()) {
            let low = (a..=b).min_by(|&p, &q| z[p].total_cmp(&z[q])).unwrap_or(a);
            (spans[k - 1].end, spans[k].start) = (low, low);
        }
    }

    // Touching peaks share one baseline. Where the trace dips below it, the baseline breaks there.
    // It also breaks where the next peak starts so far away that both should have faded to nothing.
    let flank = |p: Span, way: isize| {
        let foot = if way > 0 { p.end } else { p.start };
        let level = (z[p.apex] + z[foot].min(0.0)) / 2.0;
        (0..p.apex.abs_diff(foot)).take_while(|k| z[(p.apex as isize + way * *k as isize) as usize] > level).count() as f64
    };
    let faded = |a: Span, b: Span| (a.end - a.apex) as f64 > 4.0 * flank(a, 1) && (b.apex - b.start) as f64 > 3.0 * flank(b, -1);
    // Two forms that turn into each other on the column leave a level bridge between their peaks. It
    // belongs to both, so it is cut in the middle.
    let mut bridges = vec![];
    for k in 1..spans.len() {
        let (a, b) = (spans[k - 1], spans[k]);
        let (fa, fb) = (flank(a, 1) as usize, flank(b, -1) as usize);
        let (from, to) = (a.apex + 3 * fa.max(1), b.apex.saturating_sub(3 * fb.max(1)));
        if to < from + half || to - from > 12 * (fa + fb) {
            continue;
        }
        let (lo, hi) = z[from..=to].iter().fold((f64::MAX, f64::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
        let small = z[a.apex].min(z[b.apex]);
        let before = z[a.apex.saturating_sub(4 * flank(a, -1) as usize)];
        let after = z[(b.apex + 4 * flank(b, 1) as usize).min(n - 1)];
        if lo > (3.0 * sway).max(0.01 * small) && hi < 0.3 * small && lo > 0.6 * hi && before.max(after) < 0.3 * lo {
            let mid = (a.apex + b.apex) / 2;
            (spans[k - 1].end, spans[k].start) = (mid, mid);
            bridges.push((mid, percent((lo + hi) / 2.0 / small)));
        }
    }
    let grouped = |spans: &[Span]| {
        let mut groups: Vec<(usize, usize)> = vec![];
        for k in 0..spans.len() {
            match groups.last_mut() {
                Some(g) if spans[g.1].end == spans[k].start && (bridges.iter().any(|b| b.0 == spans[k].start) || !faded(spans[g.1], spans[k])) => g.1 = k,
                _ => groups.push((k, k)),
            }
        }
        groups
    };
    let groups = grouped(&spans);
    // No group ends halfway up a slope. Where the trace goes on falling as steeply as the side of
    // the peak itself, the end follows it down.
    for (g, &(a, b)) in groups.iter().enumerate() {
        let steepest = |from: usize, to: usize| d[from..=to].iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let (first, last) = (spans[a], spans[b]);
        let (up, down) = (0.3 * steepest(first.start, first.apex), 0.3 * steepest(last.apex, last.end));
        let floor = if g > 0 { spans[groups[g - 1].1].end } else { 0 };
        let roof = groups.get(g + 1).map_or(n - 1, |q| spans[q.0].start);
        let mut at = first.start;
        while at > floor && d[at] > low && (d[at] > up || at < first.start) && z[at] > 0.1 * z[first.apex] { at -= 1 }
        spans[a].start = at;
        let mut at = last.end;
        while at < roof && d[at] < -low && (d[at] < -down || at > last.end) && z[at] > 0.1 * z[last.apex] { at += 1 }
        spans[b].end = at;
        // The same when a bump on the slope stopped it: one foot on the ground, the other high up
        // while the trace goes on falling beside it.
        let tallest = spans[a..=b].iter().map(|p| z[p.apex]).fold(0.0, f64::max);
        let lowest = |from: usize, to: usize| (from..=to).min_by(|&a, &b| z[a].total_cmp(&z[b])).unwrap_or(from);
        let (from, to) = (spans[a].start, spans[b].end);
        let (before, after) = (lowest(floor.max(from.saturating_sub(12 * half)), from), lowest(to, roof.min(to + 12 * half)));
        let high = |foot: usize, further: usize| z[foot] > 0.1 * tallest && z[further] < 0.5 * z[foot];
        if z[from] < 0.1 * tallest && high(to, after) {
            spans[b].end = after;
        } else if z[to] < 0.1 * tallest && high(from, before) {
            spans[a].start = before;
        }
    }
    let mut groups = grouped(&spans);
    let raw: Vec<f64> = y.iter().zip(&base).map(|(y, b)| y - b).collect();
    let mut taken = vec![false; n];
    spans.iter().for_each(|p| taken[p.start..=p.end].fill(true));
    let quiet = Quiet { raw: &raw, smooth: &z, taken: &taken, half, sway };
    let ends: Vec<(usize, usize)> = groups.iter().map(|&(a, b)| {
        let (from, to) = (spans[a].start, spans[b].end);
        // Counted from the lower foot: the line up to a foot still high on the tail hides part of the peak.
        let most = 1.15 * (z[from..=to].iter().sum::<f64>() - z[from].min(z[to]) * (to - from + 1) as f64).max(0.0);
        let fits = |a: usize, b: usize| over(&z, a, b) <= most + 2.0 * sway * (b - a) as f64;
        let start = quiet.settle(from, false, if a > 0 { spans[a - 1].end } else { 0 });
        let end = quiet.settle(to, true, spans.get(b + 1).map_or(n - 1, |q| q.start));
        (if fits(start, to) { start } else { from }, if fits(from, end) { end } else { to })
    }).collect();
    for (&(a, b), &(start, end)) in groups.iter().zip(&ends) {
        (spans[a].start, spans[b].end) = (start, end);
        taken[start..=end].fill(true);
    }
    let quiet = Quiet { raw: &raw, smooth: &z, taken: &taken, half, sway };
    let mut out = vec![];
    while let Some((a, b)) = (!groups.is_empty()).then(|| groups.remove(0)) {
        let (gs, ge) = (spans[a].start, spans[b].end);
        let (off_start, off_end) = (gs <= 2 && cut_start, ge + 3 >= n && cut_end);
        let ends = match (off_start, off_end) {
            // Half a peak has one foot on the ground. The baseline runs level from there.
            (true, false) => (s[ge], s[ge]),
            (false, true) => (s[gs], s[gs]),
            _ => {
                let (l, r) = quiet.rest(gs, ge);
                (l + base[gs], r + base[ge])
            }
        };
        let through = |i: usize, (l, r): (f64, f64)| l + (r - l) * (i - gs) as f64 / (ge - gs).max(1) as f64;
        let worst = (a..b)
            .map(|k| (k, s[spans[k].end] - through(spans[k].end, (s[gs], s[ge]))))
            .min_by(|p, q| p.1.total_cmp(&q.1));
        if let Some((k, _)) = worst.filter(|w| w.1 < -sigma && !off_start && !off_end) {
            groups.insert(0, (k + 1, b));
            groups.insert(0, (a, k));
            continue;
        }
        // On a solvent gradient the baseline bends. Under a short stretch its course is known well
        // enough to follow. Elsewhere it is a straight line.
        let bow = |i: usize| base[i] - through(i, (base[gs], base[ge]));
        let bent = !off_start && !off_end && ge - gs <= 24 * half && (gs..=ge).any(|i| bow(i).abs() > sway);
        let line = |i: usize| through(i, ends) + if bent { bow(i) } else { 0.0 };
        for k in a..=b {
            let kind = format!("{}{}", if k == a { 'B' } else { 'V' }, if k == b { 'B' } else { 'V' });
            let mut p = measure(sig, &s, spans[k], &line, kind);
            if a == b && (p.height < 0.6 * min_height || p.area <= 0.0) {
                continue;
            }
            if bent {
                p.baseline_curve = Some(traced(sig, spans[k].start, spans[k].end, &line));
            }
            // The straight line and the learned course are both fair baselines. Where the area hangs on
            // which of them is drawn, that has to be said.
            let differ = (spans[k].start..=spans[k].end).map(bow).sum::<f64>().abs() * sig.step_min * sig.area_factor() / p.area.abs();
            if differ > 0.05 {
                p.warnings.push(format!("The baseline bends under this peak. Drawn straight or curved, the area differs by {:.0}%", 100.0 * differ));
            }
            for (_, high) in bridges.iter().filter(|q| k > a && q.0 == spans[k].start || k < b && q.0 == spans[k].end) {
                p.warnings.push(format!("{PLATEAU} it and its neighbour, at {high} of the lower one's height. Two forms that turn into each other on the column do that. What lies between them was split down the middle"));
            }
            // How far the trace comes down on each side, against this peak's own height.
            let valley = [(k > a).then(|| spans[k].start), (k < b).then(|| spans[k].end)].into_iter().flatten().map(|i| s[i] - line(i)).fold(f64::MIN, f64::max);
            if valley > 0.0 && p.height > 0.0 {
                p.peak_to_valley = Some(p.height / valley);
            }
            let mut seen: Vec<usize> = shoulders(&d, spans[k], bend, 0.08).into_iter().map(|(i, _)| i).collect();
            if let Some(wide) = p.width_half_min.map(|w| w / sig.step_min) {
                let (from, to) = (spans[k].start, spans[k].end);
                let own: Vec<f64> = (from..=to).map(|i| y[i] - line(i)).collect();
                let top = index(sig, p.retention_min).clamp(from, to);
                let beside = |shared: bool, at: usize| if shared { (s[at] - line(at)).max(0.0) } else { 0.0 };
                let bent = bulges(&own, top - from, wide, sigma, sway, (beside(k > a, from), beside(k < b, to)));
                for i in bent.into_iter().map(|i| i + from) {
                    if seen.iter().all(|&q| (q < top) != (i < top)) {
                        // The second peak stands a little further out than the bend it makes.
                        let out = (0.2 * wide) as usize;
                        seen.push(if i < top { i.saturating_sub(out).max(from) } else { (i + out).min(to) });
                    }
                }
                seen.sort();
            }
            p.shoulders = seen.into_iter().map(|i| sig.time(i)).collect();
            if k == a && off_start || k == b && off_end {
                let (place, chosen) = if k == a && off_start { ("starts", set.from_min.is_some()) } else { ("ends", set.to_min.is_some()) };
                p.warnings.push(format!("Cut off: {} {place} on this peak, so its area is not complete", if chosen { "the chosen time window" } else { "the run" }));
            }
            out.push(p);
        }
    }
    // Nothing big may go missing without a word.
    let mut covered = vec![false; n];
    out.iter().for_each(|p| covered[index(sig, p.start_min)..=index(sig, p.end_min)].fill(true));
    let high = |i: usize| !covered[i] && z[i] > 5.0 * clear;
    let (mut bare, mut at) = (vec![], 0);
    while at < n {
        let end = (at..n).find(|&i| !high(i)).unwrap_or(n);
        if end - at > half {
            let top = (at..end).max_by(|&a, &b| z[a].total_cmp(&z[b])).unwrap_or(at);
            bare.push([sig.time(at), sig.time(top), sig.time(end - 1), z[at..end].iter().sum::<f64>() * sig.step_min * sig.area_factor()]);
        }
        at = end + 1;
    }
    // A dip comes back to the ground on both sides, and is no wider than a peak might be.
    let down: Vec<f64> = d.iter().map(|v| -v).collect();
    let dips = walk(&down, up, low, half).into_iter()
        .filter(|p| -z[p.apex] > 2.0 * clear && z[p.start].max(z[p.end]) > 0.3 * z[p.apex] && p.end - p.start < 30 * half)
        .map(|p| {
            let feet = s[p.start] + (s[p.end] - s[p.start]) * (p.apex - p.start) as f64 / (p.end - p.start).max(1) as f64;
            (sig.time(p.apex), (-z[p.apex]).min(feet - s[p.apex]))
        })
        .filter(|d| d.1 > 2.0 * clear && sunken(&s, index(sig, d.0), half, d.1)).collect();
    Found { peaks: out, unquiet, notes, done: vec![], peak_width_min: width, widening: 0.0, sway, clear, bare, dips, folded: None }
}

/// A bent baseline as a row of points, close enough together to look and measure like a curve.
fn traced(sig: &Signal, from: usize, to: usize, line: &dyn Fn(usize) -> f64) -> Vec<[f64; 2]> {
    (0..=16).map(|j| from + (to - from) * j / 16).map(|i| [sig.time(i), line(i)]).collect()
}

/// Area above a straight line between two points.
fn over(z: &[f64], a: usize, b: usize) -> f64 {
    z[a..=b].iter().sum::<f64>() - (z[a] + z[b]) / 2.0 * (b - a + 1) as f64
}

/// A number short enough to read.
fn percent(part: f64) -> String {
    let v = 100.0 * part.max(0.0);
    if v < 10.0 { format!("{v:.1}%") } else { format!("{v:.0}%") }
}

fn short(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let places = (1 - libm::log10(v.abs()).floor() as i32).max(0) as usize;
    format!("{v:.places$}")
}

fn half_window(sig: &Signal, width_min: f64) -> usize {
    ((width_min / sig.step_min / 2.0).round() as usize).clamp(2, 1000)
}

/// Ten steps to every factor of ten: 0.01, 0.0126, 0.0158 and so on. Runs alike then get the same number.
fn step(v: f64) -> f64 {
    let v = libm::exp10((libm::log10(v) * 10.0).round() / 10.0);
    let digits = libm::exp10(3.0 - libm::log10(v).floor());
    (v * digits).round() / digits
}

/// The width to start from: 0.08 minutes. Volumes come in every size, from a fraction of a
/// millilitre to litres, so there it is a fixed part of the run.
fn plain_width(sig: &Signal) -> f64 {
    if sig.axis.is_none() { 0.08 } else { step((sig.step_min * sig.values.len() as f64 / 200.0).max(1e-9)) }
}

/// The plate count. It says something only for a peak that comes out after the injection.
fn plates(retention: f64, width: f64) -> Option<f64> {
    (retention > 0.0).then(|| 5.54 * (retention / width).powi(2))
}

/// The peak widths of a run, measured. The plain one when there is nothing to measure.
fn widths(sig: &Signal) -> Widths {
    // A peak too merged to have a width still has a distance to its valley.
    let width_of = |p: &Peak| p.width_half_min.unwrap_or(1.2 * (p.retention_min - p.start_min).min(p.end_min - p.retention_min));
    let set = Settings { overlap: Overlap::Drop, ..Settings::default() };
    let sigma = noise(&sig.values);
    let mut width = plain_width(sig);
    let mut seen = vec![];
    // A window made for narrow peaks sees only noise where a protein takes a minute to come out. When
    // it finds nothing at all, wider ones are tried, and a peak has to stand well out of the noise.
    let nothing = |width: f64, least: f64| !integrate(sig, &set, width, 0.0).peaks.iter().any(|p| p.height > least);
    if nothing(width, 0.0) {
        // Noise that wanders slowly looks like a broad peak. How far the means of short stretches lie
        // apart shows how much of it there is.
        let slow = |width: f64| {
            let means: Vec<f64> = sig.values.chunks_exact(((width / sig.step_min / 4.0) as usize).max(1)).map(|c| c.iter().sum::<f64>() / c.len() as f64).collect();
            noise_of(means.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).collect())
        };
        let mut wider = 2.0 * width;
        while wider < 0.125 * sig.step_min * sig.values.len() as f64 {
            if !nothing(wider, 10.0 * sigma.max(slow(wider))) {
                width = wider;
                break;
            }
            wider *= 2.0;
        }
    }
    for _ in 0..5 {
        let thin = thinned(sig, width);
        let found = integrate(&thin, &set, width, visible(sig, &thin, || sigma));
        let mut w: Vec<(f64, f64)> = found.peaks.iter().filter(|p| p.height > 30.0 * sigma).map(|p| (p.retention_min, width_of(p))).filter(|w| w.1 >= 3.0 * sig.step_min).collect();
        if w.is_empty() {
            w = found.peaks.iter().map(|p| (p.retention_min, width_of(p))).filter(|w| w.1 >= 3.0 * sig.step_min).collect();
        }
        if w.is_empty() {
            break;
        }
        if let Some(widths) = widening(&w) {
            return widths;
        }
        let at = w.len() / 4;
        let usual = w.select_nth_unstable_by(at, |a, b| a.1.total_cmp(&b.1)).1.1;
        // Whatever the many small ones are like, a peak that stands out has to fit.
        let tall = found.peaks.iter().map(|p| p.height).fold(0.0, f64::max);
        let narrow = found.peaks.iter().filter(|p| p.height > 0.05 * tall && p.height > 30.0 * sigma).map(width_of).filter(|w| *w >= 3.0 * sig.step_min).fold(usual, f64::min);
        let next = step(0.8 * narrow);
        if seen.contains(&next.to_bits()) || libm::log(next / width).abs() < 0.2 {
            break;
        }
        seen.push(width.to_bits());
        width = next;
    }
    Widths { narrowest: width, widening: 0.0 }
}

/// Under a constant solvent or temperature every peak has much the same plate count, so its width
/// is a fixed part of its time. That holds when time explains most of the difference in width.
fn widening(w: &[(f64, f64)]) -> Option<Widths> {
    let (first, last) = w.iter().fold((f64::MAX, 0.0f64), |(a, b), w| (a.min(w.0), b.max(w.0)));
    if w.len() < 4 || first <= 0.0 || last < 2.5 * first {
        return None;
    }
    let plain = spread(&w.iter().map(|w| libm::log(w.1)).collect::<Vec<_>>());
    let mut ratio: Vec<f64> = w.iter().map(|w| libm::log(w.1 / w.0)).collect();
    if spread(&ratio) > 0.5 * plain {
        return None;
    }
    let at = w.len() / 4;
    let part = 0.8 * libm::exp(*ratio.select_nth_unstable_by(at, f64::total_cmp).1);
    Some(Widths { narrowest: step(part * first), widening: step(part) })
}

fn measure(sig: &Signal, s: &[f64], p: Span, line: &dyn Fn(usize) -> f64, kind: String) -> Peak {
    let y = &sig.values;
    let net = |i: usize| y[i] - line(i);
    let area: f64 = (p.start..p.end).map(|i| (net(i) + net(i + 1)) / 2.0).sum::<f64>() * sig.step_min * sig.area_factor();
    // Adding up evens out the noise, so areas come from the trace as it is. Heights and widths hang
    // on a few points, and those are read from the trace with its noise reduced.
    let net = |i: usize| s[i] - line(i);
    let top = (p.start..=p.end).max_by(|&a, &b| net(a).total_cmp(&net(b))).unwrap_or(p.apex);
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
    // Where a neighbour hides one side, the other side counts twice.
    let half_way = (cross(top, p.start, 0.5).map(|c| apex - c), cross(top, p.end, 0.5).map(|c| c - apex));
    let width = match half_way {
        (Some(f), Some(b)) => Some(f + b),
        (Some(one), None) | (None, Some(one)) => Some(2.0 * one),
        _ => None,
    }.map(|w| w * sig.step_min);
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
        baseline_curve: None,
        manual: false,
        plates: width.and_then(|w| plates(retention, w)),
        tailing: sides(0.05).filter(|s| s.0 > 0.0).map(|(f, b)| (f + b) / (2.0 * f)),
        asymmetry: sides(0.1).filter(|s| s.0 > 0.0).map(|(f, b)| b / f),
        resolution: None,
        signal_to_noise: None, noise_widths: None, noise_span: None,
        retention_factor: None,
        peak_to_valley: None,
        shoulders: vec![],
        area_percent: 0.0,
        dip: false,
        warnings: vec![],
        riders: 0.0,
        outline: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The filter written out as its definition: every point sums its whole window.
    fn smooth_plainly(y: &[f64], half: usize) -> (Vec<f64>, Vec<f64>) {
        let n = y.len();
        (0..n).map(|i| {
            let m = half.min(i).min(n - 1 - i);
            if m == 0 {
                return (y[i], 0.0);
            }
            let mf = m as f64;
            let norm = (2.0 * mf - 1.0) * (2.0 * mf + 1.0) * (2.0 * mf + 3.0) / 3.0;
            let (mut a, mut b, mut sq) = (0.0, 0.0, 0.0);
            for k in 0..=2 * m {
                let x = k as f64 - mf;
                a += (3.0 * mf * mf + 3.0 * mf - 1.0 - 5.0 * x * x) / norm * y[i + k - m];
                b += x * y[i + k - m];
                sq += x * x;
            }
            (a, b / sq)
        }).unzip()
    }

    #[test]
    fn running_sums_give_the_same_filter() {
        for (n, half) in [(1, 5), (2, 2), (7, 5), (900, 2), (5000, 61), (5000, 600), (40_000, 200)] {
            let mut r = 7u64;
            // A big offset and a tall narrow peak are the hard cases for running sums.
            let y: Vec<f64> = (0..n).map(|i| {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let z = (i as f64 - n as f64 / 3.0) / 9.0;
                5000.0 + 2e6 * (-0.5 * z * z).exp() + (r >> 40) as f64 * 1e-9
            }).collect();
            let ((s, d), (s0, d0)) = (smooth(&y, half), smooth_plainly(&y, half));
            for i in 0..n {
                assert!((s[i] - s0[i]).abs() < 1e-6 && (d[i] - d0[i]).abs() < 1e-8, "n {n} half {half} at {i}: {} {} {} {}", s[i], s0[i], d[i], d0[i]);
            }
        }
    }

    #[test]
    fn stretches_side_by_side_change_nothing() {
        let y: Vec<f64> = (0..3000).map(|i| (i as f64 * 0.01).sin() * 50.0 + (i as f64 * 12.9898).sin() * 0.3).collect();
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        for (n, half) in [(3000, 1), (3000, 2), (3000, 7), (2999, 25), (2001, 50), (3000, 400), (40, 25), (1, 3), (0, 3)] {
            let (mut s, mut d) = (vec![0.0; n], vec![0.0; n]);
            one_by_one(&y[..n], half, 0, usize::MAX, &mut s, &mut d);
            let (fast_s, fast_d) = smooth(&y[..n], half);
            assert_eq!((bits(&s), bits(&d)), (bits(&fast_s), bits(&fast_d)), "{n} points, half {half}");
        }
    }

    #[test]
    fn picks_only_where_the_whole_stretch_is_calm() {
        let n = 500;
        for every in [1, 2, 3, 17, 90, 600] {
            let calm: Vec<bool> = (0..n).map(|i| (i * i / 7 + i) % every != every - 1).collect();
            for len in [1, 2, 3, 20, 499, 500, 700] {
                for count in [n, n - 2, (n + 1usize).saturating_sub(len)] {
                    let plainly: Vec<f64> = (0..count).filter(|&i| calm[i..(i + len).min(n)].iter().all(|c| *c)).map(|i| i as f64).collect();
                    assert_eq!(pick((0..count).map(|i| i as f64), &calm, len), plainly, "every {every}, len {len}, {count} values");
                }
            }
        }
    }
}
