//! Which peak is which compound. Each compound takes the nearest peak in its time window, and the
//! windows move along when several compounds show that the whole run came earlier or later.
use crate::{engine::Compound, integrate::Peak};

/// How far, in windows, a run may have moved.
const REACH: f64 = 2.0;
/// A match counts as better when its peak is this many times larger.
const BIGGER: f64 = 3.0;
/// Peaks below this part of the area around the compounds say nothing about where a run has moved.
const SHARE: f64 = 0.005;
/// A peak this many times larger in the same window is worth a warning.
pub const RIVAL: f64 = 5.0;

#[derive(Default)]
pub struct Matches {
    /// The peak of each compound, by its place in the list.
    pub peaks: Vec<Option<usize>>,
    /// Where each compound was looked for.
    pub at: Vec<f64>,
    pub follows: bool,
}

impl Matches {
    /// Says how far the windows moved, if they did.
    pub fn moved(&self, compounds: &[Compound], along: &str) -> Option<String> {
        if !self.follows {
            return None;
        }
        let by = || self.at.iter().zip(compounds).map(|(t, c)| t - c.retention_min);
        let (least, most) = (by().map(f64::abs).fold(f64::MAX, f64::min), by().map(f64::abs).fold(0.0, f64::max));
        let span = if most - least < 0.0051 { format!("{most:.2}") } else { format!("{least:.2} to {most:.2}") };
        Some(format!("Peaks come {span} {along} {} than the method says. Several compounds agree on it, so the time windows moved along in this run", if by().sum::<f64>() > 0.0 { "later" } else { "earlier" }))
    }
}

/// A peak is used once, and the closest pair goes first.
fn nearest(compounds: &[Compound], peaks: &[Peak], at: &[f64]) -> Vec<Option<usize>> {
    let mut taken = vec![false; peaks.len()];
    let mut match_of = vec![None; compounds.len()];
    let mut pairs: Vec<(f64, usize, usize)> = vec![];
    for (c, q) in compounds.iter().enumerate() {
        for (k, p) in peaks.iter().enumerate() {
            let d = (p.retention_min - at[c]).abs();
            if d <= q.window_min {
                pairs.push((d, c, k));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, c, k) in pairs {
        if match_of[c].is_none() && !taken[k] {
            (match_of[c], taken[k]) = (Some(k), true);
        }
    }
    match_of
}

pub fn identify(compounds: &[Compound], peaks: &[Peak], fixed: bool) -> Matches {
    let home: Vec<f64> = compounds.iter().map(|c| c.retention_min).collect();
    let still = nearest(compounds, peaks, &home);
    match (!fixed).then(|| follow(compounds, peaks, &home, &still)).flatten() {
        Some((at, found)) => Matches { peaks: found, at, follows: true },
        None => Matches { peaks: still, at: home, follows: false },
    }
}

/// Looks for one move of the whole run that explains it better: the same time for every compound,
/// as after a change in dead volume, or the same proportion, as after a change in flow. Someone has
/// to gain a much larger peak and nobody may lose one. A single compound could always have met a
/// stranger, so at least two have to agree, and two for every one that sat better before.
fn follow(compounds: &[Compound], peaks: &[Peak], home: &[f64], still: &[Option<usize>]) -> Option<(Vec<f64>, Vec<Option<usize>>)> {
    if compounds.len() < 2 {
        return None;
    }
    let reach = |c: &Compound| REACH * c.window_min;
    let low = compounds.iter().map(|c| c.retention_min - reach(c)).fold(f64::MAX, f64::min);
    let high = compounds.iter().map(|c| c.retention_min + reach(c)).fold(f64::MIN, f64::max);
    let area = |k: Option<usize>| k.map_or(0.0, |k| peaks[k].area.max(0.0));
    let least = SHARE * peaks.iter().filter(|p| (low..=high).contains(&p.retention_min)).map(|p| p.area.max(0.0)).sum::<f64>();
    let mut best: Option<(f64, Vec<f64>, Vec<Option<usize>>)> = None;
    for c in compounds {
        for p in peaks {
            let d = p.retention_min - c.retention_min;
            if d.abs() > reach(c) || p.area < least || p.area <= 0.0 {
                continue;
            }
            for flow in [false, true] {
                let at: Vec<f64> = home.iter().map(|t| if flow { t * p.retention_min / c.retention_min } else { t + d }).collect();
                if at.iter().zip(compounds).any(|(t, c)| (t - c.retention_min).abs() > 1.5 * reach(c)) {
                    continue;
                }
                let found = nearest(compounds, peaks, &at);
                // The area it explains, counting less towards the edge of a window.
                let score: f64 = found.iter().zip(&at).zip(compounds).filter_map(|((k, t), c)| k.map(|k| area(Some(k)) * (1.0 - ((peaks[k].retention_min - t) / c.window_min).powi(2)))).sum();
                if best.as_ref().map_or(true, |b| score > b.0 * (1.0 + 1e-9)) {
                    best = Some((score, at, found));
                }
            }
        }
    }
    let (_, at, found) = best?;
    let large = |k: Option<usize>| area(k) > 0.0 && area(k) >= least;
    let (mut gain, mut closer, mut farther) = (0, 0, 0);
    for (c, q) in compounds.iter().enumerate() {
        let (was, is) = (still[c], found[c]);
        if large(was) && area(was) >= BIGGER * area(is) {
            return None;
        }
        if large(is) && area(is) >= BIGGER * area(was) {
            gain += 1;
        } else if let Some(k) = is.filter(|_| is == was && large(is)) {
            // The same peak either way: does it now sit nearer the middle of its window?
            let off = |t: f64| (peaks[k].retention_min - t).abs() / q.window_min;
            let (before, after) = (off(home[c]), off(at[c]));
            closer += usize::from(before >= 0.25 && after <= before / 2.0);
            farther += usize::from(after >= 0.25 && before <= after / 2.0);
        }
    }
    (gain >= 1 && gain + closer >= 2 && gain + closer > 2 * farther).then_some((at, found))
}

/// The largest other peak in the window of a compound that no other compound took, if it is much larger.
pub fn rival<'a>(c: usize, compounds: &[Compound], peaks: &'a [Peak], m: &Matches) -> Option<&'a Peak> {
    let own = &peaks[m.peaks[c]?];
    peaks
        .iter()
        .enumerate()
        .filter(|(k, p)| (p.retention_min - m.at[c]).abs() <= compounds[c].window_min && !m.peaks.contains(&Some(*k)))
        .map(|(_, p)| p)
        .max_by(|a, b| a.area.total_cmp(&b.area))
        .filter(|p| own.area > 0.0 && p.area >= RIVAL * own.area)
}
