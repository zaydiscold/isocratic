//! Related substances: every other peak as a percentage, corrected for its own response.
use crate::{engine::Compound, integrate::Peak};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Against {
    /// Percent of everything that counts, the main compound included. Area normalisation.
    #[default]
    Total,
    /// Percent of the main peak in the same run.
    Main,
    /// Percent by a diluted solution of the main compound.
    Reference,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    /// Sample name of the runs that hold it.
    pub sample: String,
    /// What it stands for, for example 0.1 when it was diluted 1000 times.
    pub percent: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Related {
    /// The compound that the others are compared with.
    pub main: String,
    #[serde(default)]
    pub against: Against,
    #[serde(default)]
    pub reference: Option<Reference>,
    /// Only what is above this percentage is reported and added up.
    #[serde(default)]
    pub threshold_percent: f64,
    /// Compares the rounded percentage with the threshold, as ICH Q3B does. EDQM compares it unrounded.
    #[serde(default)]
    pub round_first: bool,
    /// Places behind the point below 1%. Not given: as many as the threshold and the limits have, and
    /// at least two, because a number typed as 0.10 comes here as 0.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<i32>,
    /// Peaks before this time are not counted: solvent and salts.
    #[serde(default)]
    pub ignore_before_min: Option<f64>,
    /// Largest percentage for an impurity without a limit of its own.
    #[serde(default)]
    pub limit_percent: Option<f64>,
    #[serde(default)]
    pub limit_total_percent: Option<f64>,
}

/// A blank peak of at least this part of a peak's area takes it out of the sum.
const FROM_BLANK: f64 = 0.5;
/// A smaller one is worth a word from this part on.
const SOME_BLANK: f64 = 0.05;

/// Digits behind the point of a number as it was typed.
fn places(v: f64) -> i32 {
    v.to_string().split_once('.').map_or(0, |(_, d)| d.len() as i32)
}

/// Rounds halves up as they look on paper. In binary 0.075 is a little less than that, and would go down.
pub fn round(v: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places.clamp(0, 9));
    let shifted = v.abs() * scale;
    ((shifted + 0.5 + 1e-9 * shifted.max(1.0)).floor() / scale).copysign(v)
}

impl Related {
    /// Places behind the point that a percentage below 1% is given with.
    pub fn places(&self) -> i32 {
        self.decimals.unwrap_or_else(|| [Some(self.threshold_percent), self.limit_percent, self.limit_total_percent].into_iter().flatten().filter(|v| *v < 1.0).map(places).fold(2, i32::max))
    }

    /// Below 1% with those places, from there on with one (ICH Q3A, Q3B).
    pub fn rounded(&self, percent: f64) -> f64 {
        round(percent, if percent < 1.0 { self.places() } else { 1 })
    }

    pub fn sound(&self, compounds: &[Compound]) -> Result<(), String> {
        if !compounds.iter().any(|c| c.name == self.main) {
            return Err(format!("Related substances: the main compound {} is not in the list of compounds", self.main));
        }
        if !(self.threshold_percent >= 0.0) || self.limit_percent.iter().chain(&self.limit_total_percent).any(|l| !(*l >= 0.0)) {
            return Err("Related substances: a percentage cannot be below zero".into());
        }
        if self.decimals.is_some_and(|d| !(0..=6).contains(&d)) {
            return Err("Related substances: decimals goes from 0 to 6".into());
        }
        if self.reference.as_ref().is_some_and(|r| !(r.percent > 0.0)) {
            return Err("Related substances: the reference solution must stand for more than 0%".into());
        }
        Ok(())
    }
}

/// What a run of related substances needs to know about itself and the runs around it.
pub struct Sample<'a> {
    pub peaks: &'a [Peak],
    /// The peak of each compound, in the order of the method.
    pub found: &'a [Option<usize>],
    /// Name and peaks of every blank.
    pub blanks: &'a [(&'a str, &'a [Peak])],
    /// Mean response of the reference solution, and its signal to noise.
    pub reference: Option<(f64, Option<f64>)>,
    pub height: bool,
    /// The compound added to every run on purpose. It is no impurity.
    pub internal: Option<usize>,
    /// What stands behind a place in the run, such as "min".
    pub along: &'a str,
}

/// The table of one run: every peak with its percentage, or the reason why it does not count.
pub fn table(r: &Related, compounds: &[Compound], s: &Sample) -> Value {
    let size = |p: &Peak| if s.height { p.height } else { p.area };
    let main = compounds.iter().position(|c| c.name == r.main).and_then(|c| s.found[c]);
    let Some(main) = main.filter(|k| size(&s.peaks[*k]) > 0.0) else {
        return json!({ "problem": format!("{} was not found in this run, so there is nothing to compare with", r.main), "peaks": [], "total": null, "pass": false });
    };
    let top = &s.peaks[main];
    let who = |k: usize| s.found.iter().position(|f| *f == Some(k)).map(|c| &compounds[c]);
    let factor = |k: usize| who(k).and_then(|c| c.relative_response).filter(|_| k != main).unwrap_or(1.0);
    // The largest blank peak whose top lies within half a width.
    let blank = |p: &Peak| {
        let near = p.width_half_min.unwrap_or(0.04) / 2.0;
        s.blanks.iter().flat_map(|(name, list)| list.iter().map(move |b| (*name, b))).filter(|(_, b)| (b.retention_min - p.retention_min).abs() <= near && size(b) > 0.0).max_by(|a, b| size(a.1).total_cmp(&size(b.1)))
    };
    let mut notes = vec![];
    let ignored: Vec<Option<String>> = s.peaks.iter().enumerate().map(|(k, p)| {
        if k == main {
            return None;
        }
        if s.internal.is_some_and(|i| s.found[i] == Some(k)) {
            return Some("internal standard".into());
        }
        if size(p) <= 0.0 {
            return Some("nothing above the baseline".into());
        }
        if let Some(t) = r.ignore_before_min.filter(|t| p.retention_min < *t) {
            return Some(format!("before {t} {}", s.along));
        }
        blank(p).filter(|(_, b)| size(b) >= FROM_BLANK * size(p)).map(|(name, _)| format!("also in the blank {name}"))
    }).collect();
    let corrected = |k: usize| size(&s.peaks[k]) / factor(k);
    let all: f64 = (0..s.peaks.len()).filter(|k| ignored[*k].is_none()).map(corrected).sum();
    let (full, stands_for) = match r.against {
        Against::Total => (all, 100.0),
        Against::Main => (size(top), 100.0),
        Against::Reference => match (s.reference, &r.reference) {
            (Some((mean, _)), Some(q)) => (mean, q.percent),
            _ => return json!({ "problem": "there is no reference solution to compare with", "peaks": [], "total": null, "pass": false }),
        },
    };
    let (mut total, mut good) = (0.0, true);
    let rows: Vec<Value> = s.peaks.iter().enumerate().map(|(k, p)| {
        let percent = ignored[k].is_none().then(|| stands_for * corrected(k) / full);
        let rounded = percent.map(|v| r.rounded(v));
        let above = percent.zip(rounded).is_some_and(|(v, w)| if r.round_first { w > r.threshold_percent + 1e-12 } else { v > r.threshold_percent * (1.0 + 1e-12) });
        let reported = k != main && above;
        let mut limit = None;
        let mut pass = None;
        if reported {
            total += percent.unwrap_or(0.0);
            limit = who(k).and_then(|c| c.limit_percent).or(r.limit_percent);
            pass = limit.zip(rounded).map(|(l, v)| v <= l + 1e-12);
            good &= pass != Some(false);
        }
        if let Some((name, b)) = blank(p).filter(|(_, b)| ignored[k].is_none() && size(b) >= SOME_BLANK * size(p)) {
            notes.push(format!("The blank {name} holds {:.0}% of the peak at {:.3} {}. It still counts here", 100.0 * size(b) / size(p), p.retention_min, s.along));
        }
        json!({
            "peak": k, "compound": who(k).map(|c| &c.name), "main": k == main, "retention_min": p.retention_min, "relative_retention": p.retention_min / top.retention_min, "area": size(p),
            "relative_response": factor(k), "percent": percent, "rounded": rounded, "reported": reported, "ignored": ignored[k], "limit": limit, "pass": pass, "warnings": p.warnings,
        })
    }).collect();
    let rounded = r.rounded(total);
    let total_pass = r.limit_total_percent.map(|l| rounded <= l + 1e-12);
    good &= total_pass != Some(false);
    // What a peak right at the threshold would look like in this run.
    let at_threshold = match r.against {
        Against::Reference => s.reference.and_then(|q| q.1).map(|sn| sn * r.threshold_percent / stands_for),
        _ => top.signal_to_noise.map(|sn| sn * r.threshold_percent / 100.0),
    };
    if let Some(sn) = at_threshold.filter(|sn| r.threshold_percent > 0.0 && *sn < 10.0) {
        notes.push(format!("A peak right at the threshold would stand only {sn:.1} times above the noise. At least 10 is usual, so small impurities may be missing"));
    }
    if r.against != Against::Reference && top.warnings.iter().any(|w| w.starts_with("Flat top")) {
        notes.push("The main peak is cut off at the detector's limit, so every percentage is too high".into());
    }
    json!({ "problem": null, "compared_with": full, "stands_for_percent": stands_for, "places": r.places(), "peaks": rows, "total": total, "total_rounded": rounded, "total_limit": r.limit_total_percent, "total_pass": total_pass, "threshold_signal_to_noise": at_threshold, "pass": good, "notes": notes })
}
