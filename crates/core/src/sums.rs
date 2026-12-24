//! From peaks to amounts, checks and a word on every sample. The engine has measured the peaks;
//! this is what follows from them across the whole sequence.
use crate::{assay::*, calibrate::*, engine::*, identify::*, integrate::*, model::{Run, Signal}, related};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// One run on its way through a sequence.
pub(crate) struct Row<'a> {
    pub item: &'a Item,
    pub run: &'a Run,
    pub role: &'a str,
    pub signal: usize,
    pub peaks: Vec<Peak>,
    /// Which peak each compound is.
    pub matches: Matches,
    pub notes: Vec<String>,
    /// What every change by hand came to.
    pub done: Vec<Done>,
}

/// What the sequence is about: minutes when nothing is said, or millilitres. The first standard says
/// it, or else the first run. The method counts the same way.
pub(crate) fn axis<'a>(rows: &[Row<'a>]) -> Option<&'a String> {
    lead(rows)?.axis.as_ref()
}

/// The trace that says what the sequence is about.
pub(crate) fn lead<'a>(rows: &[Row<'a>]) -> Option<&'a Signal> {
    let lead = rows.iter().find(|r| r.role == "standard").or(rows.first())?;
    Some(&lead.run.signals[lead.signal])
}

/// What a unit counts, and how much of that one of it is: a mAU is a thousandth of an AU.
fn counts(unit: &str) -> Option<(&'static str, f64)> {
    let u = unit.trim().to_lowercase().replace(['\u{b5}', '\u{3bc}'], "u").replace(['.', ' '], "");
    ["counts", "riu", "rfu", "cps", "abs", "au", "lu", "eu", "s/cm", "%", "v", "a", "s"].iter().find_map(|base| {
        let size = match u.strip_suffix(base)? { "" => 1.0, "k" => 1e3, "m" => 1e-3, "u" => 1e-6, "n" => 1e-9, "p" => 1e-12, "f" => 1e-15, _ => return None };
        Some((if *base == "abs" { "au" } else { *base }, size))
    })
}

/// How many times larger the numbers of `b` would be in the unit of `a`. Nothing when the two units
/// do not count the same thing, or one of them is not known here.
pub(crate) fn in_units_of(a: &Signal, b: &Signal) -> Option<f64> {
    let ((x, of), (y, to)) = (counts(&a.units)?, counts(&b.units)?);
    (x == y).then_some(to / of)
}

/// Whether the areas of two traces can be set against each other. Those of one in AU are a thousandth
/// of those of the same one in mAU. Only a trace that states no unit is given the benefit of the doubt.
pub(crate) fn comparable(a: &Signal, b: &Signal) -> bool {
    let plain = |s: &Signal| s.units.trim().to_lowercase().replace('\u{3bc}', "\u{b5}");
    let (x, y) = (plain(a), plain(b));
    let none = |u: &str| u.is_empty() || u == "units";
    a.axis == b.axis && (x == y || none(&x) || none(&y) || in_units_of(a, b) == Some(1.0))
}

impl Row<'_> {
    pub fn name(&self) -> &str {
        self.item.sample.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(&self.run.sample)
    }

    fn is(&self, role: &str) -> bool {
        self.role == role
    }

    /// Standards and checks hold something known.
    fn known(&self) -> bool {
        matches!(self.role, "standard" | "check")
    }
}

/// Drift from which a word is due when nothing takes it out, in percent.
const DRIFT: f64 = 2.0;
/// A sample with less than this part of what the others hold may not have been injected at all.
const EMPTY: f64 = 0.1;
/// One standard serves samples from 80 to 120% of it.
const NEAR_ONE: [f64; 2] = [0.8, 1.2];

/// A curve and what it was made from.
struct Curved {
    fit: Option<Fit>,
    problem: Option<String>,
}

struct Point {
    /// Place in the sequence.
    row: usize,
    amount: f64,
    response: f64,
    /// Left out by hand.
    skipped: bool,
    /// Left out because the calculation divides by the amount.
    zero: bool,
}

impl Point {
    fn used(&self) -> bool {
        !self.skipped && !self.zero
    }
}

/// Refuses what cannot be meant in one run, and says in words what can stand but should be known.
/// `saved` is a project that a program wrote: it opens as it did before, with a note.
pub(crate) fn sensible(m: &Method, item: &Item, run: &Run, role: &str, saved: bool) -> Result<Vec<String>, String> {
    let no = |text: String| Err(format!("{}: {text}", run.file));
    if item.amount.iter().chain(item.amounts.values()).any(|a| !(*a >= 0.0)) {
        return no("an amount cannot be below zero".into());
    }
    if item.dilution.is_some_and(|d| !(d > 0.0)) {
        return no("the dilution must be above zero".into());
    }
    if let Some(p) = &item.prep {
        p.sound().map_err(|e| format!("{}: {e}", run.file))?;
        if p.dilutes() && item.dilution.is_some_and(|d| d != 1.0) {
            return no("the preparation already holds a dilution. Give one or the other, or it counts twice".into());
        }
    }
    let mut notes = vec![];
    let claims = item.prep.as_ref().map(|p| p.label_claims.keys().collect::<Vec<_>>()).unwrap_or_default();
    for (word, name) in item.amounts.keys().map(|n| ("amounts", n)).chain(item.skip.iter().map(|n| ("skip", n))).chain(claims.into_iter().map(|n| ("label_claims", n))) {
        if m.compounds.iter().any(|c| c.name == *name) {
            continue;
        }
        let known: Vec<&str> = m.compounds.iter().map(|c| c.name.as_str()).collect();
        let text = format!("{word} names \"{name}\", which is not a compound of this method. It has {}", if known.is_empty() { "none".into() } else { known.join(", ") });
        if !saved {
            return no(text);
        }
        notes.push(text);
    }
    if role == "standard" && item.dilution.is_some_and(|d| d != 1.0) {
        let text = "a dilution on a standard changes nothing. Give the amount it has as injected".to_string();
        if !saved {
            return no(text);
        }
        notes.push(text);
    }
    if role == "unknown" {
        let own = item.dilution.unwrap_or(1.0);
        if let Some(d) = run.hints.dilution.filter(|d| *d > 0.0 && (d / own - 1.0).abs() > 1e-9 && !item.prep.as_ref().is_some_and(Prep::dilutes)) {
            notes.push(format!("The file says this sample was diluted {} times. The amounts here count {}", digits(d), if own == 1.0 { "no dilution".into() } else { format!("{} times", digits(own)) }));
        }
        if let Some(w) = run.hints.weight.filter(|w| *w > 0.0 && *w != 1.0) {
            match item.prep.as_ref().and_then(|p| p.weight) {
                None => notes.push(format!("The file states a sample weight of {}. The amounts here do not use it", digits(w))),
                Some(p) if (p / w - 1.0).abs() > 1e-9 => notes.push(format!("The file states a sample weight of {}. The amounts here use {}", digits(w), digits(p))),
                _ => {}
            }
        }
    }
    if let Some(p) = &item.prep {
        if role != "blank" && p.weight.is_some() && !p.volumes.iter().any(|s| matches!(s, Step::Flask(_))) {
            notes.push("The preparation has a weight but no volume, so nothing is worked out from it".into());
        }
        if role == "standard" && p.weight.is_none() && !p.volumes.is_empty() {
            notes.push("The preparation has a volume but no weight, so it gives this standard no amount".into());
        }
    }
    Ok(notes)
}

/// The note on a dip where the standards give a peak, or the other way round.
const OTHER_WAY: &str = "points the other way than in the standards";
/// Warnings of a peak after which its amount cannot simply be used, and the same in short.
const WRONG_SIZE: [(&str, &str); 4] = [
    ("Flat top", "is cut off at the limit of the detector, so there is more of it than this"),
    ("Cut off", "is not complete, because the trace ends on it"),
    ("Fitted curves did not match", "is merged with a neighbour, and how much belongs to which is not known"),
    ("These peaks have another shape", "is merged with a neighbour, and how much belongs to which is not certain"),
];

/// One thing that speaks against a sample: in words, for which compounds (none means for all of
/// them), and what showed it: the place of a run in the sequence, from 1, and the check.
#[derive(Clone)]
struct Cause {
    text: String,
    of: Vec<usize>,
    shown: Option<(usize, String)>,
}
impl Cause {
    fn new(text: String, of: Vec<usize>) -> Cause {
        Cause { text, of, shown: None }
    }
}

fn joined(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Counts what was tested.
#[derive(Default)]
struct Tally {
    passed: usize,
    failed: usize,
}

impl Tally {
    fn add(&mut self, ok: bool) -> bool {
        if ok { self.passed += 1 } else { self.failed += 1 }
        ok
    }
}

pub(crate) fn work_out(m: &Method, rows: &[Row]) -> Result<Value, String> {
    let (limits, height) = (&m.limits, m.calibration.height);
    let mode = m.calibration.bracketing;
    let internal = m.calibration.internal.as_ref().and_then(|n| m.compounds.iter().position(|c| c.name == *n));
    let size = |p: &Peak| if height { p.height } else { p.area };
    let plain = |r: &Row, c: usize| r.matches.peaks[c].map(|k| size(&r.peaks[k]));
    let weighed = |r: &Row| r.item.prep.as_ref().and_then(Prep::concentration).filter(|_| r.known()).map(|c| c.0);
    let given = |r: &Row, c: usize| r.item.amounts.get(&m.compounds[c].name).copied().or(weighed(r)).or(r.item.amount);

    // How much internal standard went in. When no run says so it is the same everywhere, and one
    // will do. When some say so, the others cannot be guessed.
    let added = |r: &Row, i: usize| r.item.amounts.get(&m.compounds[i].name).copied().filter(|a| *a > 0.0);
    let anyone = internal.is_some_and(|i| rows.iter().any(|r| added(r, i).is_some()));
    let inside = |r: &Row| internal.and_then(|i| if anyone { added(r, i) } else { Some(1.0) });
    let response = |r: &Row, c: usize| match internal {
        Some(i) if i != c => {
            let beside = plain(r, i).filter(|v| *v > 0.0)?;
            Some(plain(r, c)? / beside * inside(r)?)
        }
        _ => plain(r, c),
    };

    let ours = axis(rows);
    let along = ours.map_or("min", String::as_str);
    let mut tally = Tally::default();
    let mut problems: Vec<Value> = vec![];
    // Why a run cannot be used, or should be looked at, gathered on the way.
    // With it stand the compounds a reason speaks of. None named means the whole run.
    let mut bad: Vec<Vec<Cause>> = vec![vec![]; rows.len()];
    let mut look: Vec<Vec<Cause>> = vec![vec![]; rows.len()];
    if let Some(i) = internal.filter(|_| anyone) {
        for (n, r) in rows.iter().enumerate().filter(|(_, r)| !r.is("blank") && added(r, i).is_none()) {
            tally.add(false);
            let text = format!("The amount of the internal standard {} is missing in this run, while others state it", m.compounds[i].name);
            problems.push(json!({ "run": r.item.id, "problem": text }));
            bad[n].push(Cause::new(text, vec![]));
        }
    }

    // ---- Curves ----
    let roles: Vec<&str> = rows.iter().map(|r| r.role).collect();
    let sets = sets_of(&roles);
    let sides: Vec<(Option<usize>, Option<usize>)> = (0..rows.len()).map(|n| between(&sets, n)).collect();
    let ids = |s: &[usize]| s.iter().map(|n| rows[*n].item.id).collect::<Vec<_>>();
    // Responses at two wavelengths cannot share a curve, and those in two units cannot either.
    let head = lead(rows);
    let fits = |r: &Row| head.is_none_or(|h| comparable(h, &r.run.signals[r.signal]));
    let trace = |r: &Row| r.run.signals[r.signal].name.clone();
    let channel = rows.iter().find(|r| r.is("standard") && r.matches.peaks.iter().any(Option::is_some)).map(trace);
    let on = |r: &Row| fits(r) && channel.as_ref().is_none_or(|c| *c == trace(r));
    // For every compound and run, the nearest sets that hold a standard which counts for that compound.
    let mut beside_of: Vec<Vec<(Option<usize>, Option<usize>)>> = vec![];
    let mut curves = vec![];
    let mut overall: Vec<Curved> = vec![];
    // For every compound, the curves of its brackets by the sets they come from.
    let mut own: Vec<BTreeMap<(Option<usize>, Option<usize>), Curved>> = vec![];
    let mut drifts = vec![];
    let mut drifted: Vec<(String, f64, bool)> = vec![];
    for (c, q) in m.compounds.iter().enumerate() {
        if internal == Some(c) {
            curves.push(json!({ "compound": q.name, "fit": null, "problem": null, "internal": true, "points": [] }));
            overall.push(Curved { fit: None, problem: None });
            own.push(BTreeMap::new());
            beside_of.push(sides.clone());
            continue;
        }
        let one_point = m.calibration.curve == Curve::OnePoint;
        let divides_by_amount = one_point || m.calibration.weight != Weight::None;
        let points: Vec<Point> = rows.iter().enumerate().filter(|(_, r)| r.is("standard") && on(r))
            .filter_map(|(n, r)| given(r, c).zip(response(r, c)).map(|(x, y)| Point { row: n, amount: x, response: y, skipped: r.item.skip.contains(&q.name), zero: x == 0.0 && divides_by_amount }))
            .collect();
        let through = |keep: &dyn Fn(&Point) -> bool| -> Curved {
            let used: Vec<(f64, f64)> = points.iter().filter(|p| p.used() && keep(p)).map(|p| (p.amount, p.response)).collect();
            match fit(&used, m.calibration.curve, m.calibration.weight) {
                Ok(f) => Curved { fit: Some(f), problem: None },
                Err(e) => Curved { fit: None, problem: Some(e) },
            }
        };
        let mut all = through(&|_| true);
        // A compound that the standards should hold and that none of them showed.
        let stated = rows.iter().any(|r| r.is("standard") && !r.item.skip.contains(&q.name) && given(r, c).is_some_and(|a| a > 0.0));
        let expected = m.related.as_ref().is_none_or(|r| r.main == q.name);
        let mut pass = None;
        if points.is_empty() && stated && expected {
            all.problem = Some(if rows.iter().any(|r| r.is("standard") && r.matches.peaks[c].is_some()) { "No standard has a response that can be used".into() } else { format!("{} was not found in any standard", q.name) });
            pass = Some(false);
        } else if all.fit.is_none() && points.iter().any(|p| {
            // Excluding zero from an unweighted one-point fit must not hide its failure.
            p.used() || (one_point && m.calibration.weight == Weight::None && !p.skipped)
        }) {
            pass = Some(false);
        }
        let counted: Vec<bool> = sets.iter().map(|s| points.iter().any(|p| p.used() && s.contains(&p.row))).collect();
        let none = !counted.contains(&true);
        let near: Vec<(Option<usize>, Option<usize>)> = sides.iter().map(|(a, b)| (a.and_then(|a| (0..=a).rev().find(|s| none || counted[*s])), b.and_then(|b| (b..sets.len()).find(|s| none || counted[*s])))).collect();
        let mut brackets = BTreeMap::new();
        if mode == Bracketing::Each {
            for (n, r) in rows.iter().enumerate().filter(|(_, r)| !r.is("blank")) {
                let _ = r;
                let (a, b) = near[n];
                brackets.entry((a, b)).or_insert_with(|| through(&|p| [a, b].iter().flatten().any(|s| sets[*s].contains(&p.row))));
            }
        }
        let which = |n: usize| if mode == Bracketing::Each { brackets.get(&near[n]) } else { Some(&all) };
        let mut notes: Vec<String> = vec![];
        // About the detection limit alone. No amount is the worse for it, so it is no warning.
        let rough = all.fit.as_ref().filter(|f| f.lod.is_some_and(|l| f.low > 5.0 * l)).map(|_| "This detection limit is a rough estimate, because even the lowest standard lies far above it");
        if points.iter().any(|p| p.zero) {
            notes.push("A standard with amount 0 is left out because this calculation divides by the amount".into());
        }
        if let Some(f) = &all.fit {
            notes.extend(f.bend().map(String::from));
            if m.calibration.curve == Curve::OnePoint && f.high > 1.1 * f.low {
                notes.push(format!("The standards go from {} to {}. One point treats them as one level, so use a line instead", digits(f.low), digits(f.high)));
            }
        }
        // How the same standard answers from set to set, against the curve through all of them.
        if let (Some(f), true) = (&all.fit, sets.len() > 1) {
            let level: Vec<f64> = sets.iter().filter_map(|s| {
                let v: Vec<f64> = points.iter().filter(|p| p.used() && p.amount > 0.0 && f.response(p.amount) > 0.0 && s.contains(&p.row)).map(|p| p.response / f.response(p.amount)).collect();
                (!v.is_empty()).then(|| mean(&v))
            }).collect();
            if level.len() > 1 && level[0] > 0.0 {
                let percent = 100.0 * (level[level.len() - 1] / level[0] - 1.0);
                let ok = limits.max_drift_percent.map(|l| tally.add(percent.abs() <= l));
                if mode != Bracketing::Each && percent.abs() >= DRIFT && ok != Some(true) {
                    notes.push(format!("The standards drift by {percent:+.1}% from first to last, and this curve takes the middle of that. Bracketing takes it out"));
                }
                drifted.push((q.name.clone(), percent, ok == Some(false)));
                drifts.push(json!({ "compound": q.name, "percent": percent, "sets": level.len(), "limit": limits.max_drift_percent, "pass": ok }));
            }
        }
        // Every bracket stands on its own line, so each is judged by its own.
        let good = |k: &Curved| limits.min_r2.zip(k.fit.as_ref().and_then(|f| f.r2)).map(|(l, r)| r >= l);
        if let Some(ok) = pass {
            tally.add(ok);
        } else if mode == Bracketing::Each {
            let each: Vec<bool> = brackets.values().filter_map(good).collect();
            each.iter().for_each(|ok| { tally.add(*ok); });
            pass = (!each.is_empty()).then(|| each.iter().all(|ok| *ok));
        } else if let Some(ok) = good(&all) {
            pass = Some(tally.add(ok));
        }
        let table: Vec<Value> = points.iter().map(|p| {
            let back = which(p.row).and_then(|k| k.fit.as_ref()?.amount(p.response));
            json!({ "run": rows[p.row].item.id, "amount": p.amount, "response": p.response, "skipped": p.skipped, "zero": p.zero, "back": back, "error_percent": back.filter(|_| p.amount > 0.0).map(|b| (b / p.amount - 1.0) * 100.0) })
        }).collect();
        let mut curve = json!({ "compound": q.name, "fit": all.fit, "problem": all.problem, "notes": notes, "detection_note": rough, "points": table });
        if let Some(ok) = pass {
            curve["pass"] = json!(ok);
        }
        if mode == Bracketing::Each {
            curve["brackets"] = brackets.iter().map(|((a, b), k)| json!({ "before": a.map(|s| ids(&sets[s])), "after": b.map(|s| ids(&sets[s])), "fit": k.fit, "problem": k.problem, "pass": good(k), "runs": (0..rows.len()).filter(|n| rows[*n].is("unknown") && near[*n] == (*a, *b)).map(|n| rows[n].item.id).collect::<Vec<_>>() })).collect();
        }
        curves.push(curve);
        overall.push(all);
        own.push(brackets);
        beside_of.push(near);
    }
    let curve_of = |n: usize, c: usize| -> Option<&Fit> {
        if mode == Bracketing::Each { own[c].get(&beside_of[c][n])?.fit.as_ref() } else { overall[c].fit.as_ref() }
    };

    // How wide each compound is in the standards. A peak hidden under it in a sample shows as extra width.
    let usual: Vec<Option<f64>> = (0..m.compounds.len()).map(|c| {
        let mut w: Vec<f64> = rows.iter().filter(|r| r.is("standard")).filter_map(|r| r.peaks[r.matches.peaks[c]?].width_half_min).collect();
        w.sort_by(f64::total_cmp);
        w.get(w.len() / 2).copied()
    }).collect();
    // The least that a sample in this sequence usually holds, when there are enough to say.
    let everything = |r: &Row| r.peaks.iter().map(|p| p.area.max(0.0)).sum::<f64>();
    let hold: Vec<(usize, f64)> = rows.iter().enumerate().filter(|(_, r)| r.is("unknown")).map(|(n, r)| (n, everything(r))).collect();
    // The response of the internal standard in the standards, for one unit of it.
    let beside: Option<f64> = internal.and_then(|i| {
        let v: Vec<f64> = rows.iter().filter(|r| r.is("standard") && on(r)).filter_map(|r| Some(plain(r, i)? / inside(r)?)).collect();
        (!v.is_empty()).then(|| mean(&v)).filter(|v| *v > 0.0)
    });

    // ---- Up or down ----
    // Where the standards give a peak, a dip is not the compound, however well its time fits.
    let dips = |r: &Row, c: usize| r.matches.peaks[c].map(|k| r.peaks[k].dip);
    let down: Vec<Option<bool>> = (0..m.compounds.len()).map(|c| {
        let seen: Vec<bool> = rows.iter().filter(|r| r.is("standard")).filter_map(|r| dips(r, c)).collect();
        (!seen.is_empty()).then(|| 2 * seen.iter().filter(|d| **d).count() > seen.len())
    }).collect();
    let upside = |r: &Row, c: usize| !r.is("standard") && down[c].zip(dips(r, c)).is_some_and(|(a, b)| a != b);

    // ---- Every run ----
    let has_standards = rows.iter().any(|r| r.is("standard"));
    // A blank speaks for a sample that was recorded on the same channel in the same unit.
    let alike = |a: &Row, b: &Row| comparable(&a.run.signals[a.signal], &b.run.signals[b.signal]) && trace(a) == trace(b);
    let mut runs = vec![];
    let mut untested: Vec<Value> = vec![];
    let mut values: Vec<Vec<Option<f64>>> = vec![];
    let mut claims: Vec<Vec<Option<f64>>> = vec![];
    for (n, r) in rows.iter().enumerate() {
        let (item, peaks) = (r.item, &r.peaks);
        let mut amounts = vec![];
        let mut checks = vec![];
        let mut notes = r.notes.clone();
        // Something that cannot be measured has not passed.
        let mut check = |compound: &str, what: &str, value: Option<f64>, limit: Option<f64>, least: bool| {
            if let Some(l) = limit {
                let ok = tally.add(value.is_some_and(|v| if least { v >= l } else { v.abs() <= l }));
                checks.push(json!({ "compound": compound, "check": what, "value": value, "limit": l, "at_least": least, "pass": ok }));
            }
        };
        let mut row = vec![None; m.compounds.len()];
        let mut claimed = vec![None; m.compounds.len()];
        for (c, q) in m.compounds.iter().enumerate() {
            // Only a standard can be left out of the curve. A check that is left out would be no check.
            let left_out = r.is("standard") && item.skip.contains(&q.name);
            let holds = given(r, c);
            let Some(k) = r.matches.peaks[c] else {
                amounts.push(json!({ "compound": q.name, "peak": null, "amount": null, "stated": holds, "note": "not found", "flags": [], "manual": false }));
                // A compound that no standard contains is not expected in the checks either, unless they say so.
                let somewhere = rows.iter().any(|r| r.is("standard") && r.matches.peaks[c].is_some());
                let main = m.related.as_ref().is_none_or(|x| x.main == q.name);
                if r.known() && holds != Some(0.0) && (somewhere || r.is("check") && main && holds.is_some()) {
                    check(&q.name, "Found", Some(0.0), Some(1.0), true);
                }
                continue;
            };
            let p = &peaks[k];
            let y = response(r, c);
            let f = curve_of(n, c);
            let turned = upside(r, c) || internal.is_some_and(|i| upside(r, i));
            let on_curve = f.zip(y).filter(|_| !turned).and_then(|(f, y)| f.amount(y));
            let value = on_curve.map(|v| if r.is("standard") { v } else { v * item.dilution.unwrap_or(1.0) });
            let one = m.calibration.curve == Curve::OnePoint;
            let note = if turned {
                Some(OTHER_WAY)
            } else if internal == Some(c) {
                Some("internal standard")
            } else if internal.is_some() && inside(r).is_none() {
                Some("internal standard amount missing")
            } else if y.is_none() {
                Some("internal standard not found")
            } else {
                f.zip(y).and_then(|(f, y)| match on_curve {
                    None if y > f.response(f.low) => Some("above highest standard"),
                    None => Some("does not fit the curve"),
                    Some(v) if one => (!r.is("standard") && (v < NEAR_ONE[0] * f.low || v > NEAR_ONE[1] * f.high)).then_some("outside 80 to 120% of the standard"),
                    // A limit far below the lowest standard is a guess, and no reason to call something absent.
                    Some(v) if f.lod.is_some_and(|l| v < l && f.low <= 5.0 * l) => Some("below detection limit"),
                    Some(v) if v < f.low * 0.999 && !r.is("standard") => Some("below lowest standard"),
                    Some(v) if v > f.high * 1.001 && !r.is("standard") => Some("above highest standard"),
                    Some(v) if !r.is("standard") && f.loq.is_some_and(|l| v < l && f.low <= 5.0 * l) => Some("below quantitation limit"),
                    Some(_) => None,
                })
            };
            let error = value.zip(holds.filter(|a| *a > 0.0)).filter(|_| internal != Some(c)).map(|(v, n)| (v / n - 1.0) * 100.0);
            let mut flags = p.warnings.clone();
            if let Some(o) = rival(c, &m.compounds, peaks, &r.matches) {
                flags.push(format!("A peak {:.0} times as large lies in the same time window, at {:.3} {along}. Check that this is the right one", o.area / p.area, o.retention_min));
            }
            if let Some((w, u)) = p.width_half_min.zip(usual[c]).filter(|(w, u)| !r.is("standard") && *w > 1.3 * u) {
                flags.push(format!("{:.0}% wider than in the standards. Another peak may be hidden under it", (w / u - 1.0) * 100.0));
            }
            if let Some(b) = f.and_then(Fit::bend).filter(|_| !r.is("standard") && value.is_some()) {
                flags.push(b.into());
            }
            // Every amount is divided by the internal standard, so what is wrong with that is wrong with all.
            if let Some(i) = internal.filter(|i| *i != c).and_then(|i| r.matches.peaks[i]) {
                flags.extend(peaks[i].warnings.iter().filter(|w| WRONG_SIZE.iter().any(|(start, _)| w.starts_with(start))).map(|w| format!("Internal standard: {w}")));
            }
            let mut amount = json!({ "compound": q.name, "peak": k, "amount": value, "stated": holds, "note": note, "error_percent": error, "flags": flags, "manual": p.manual });
            if let Some(v) = value.filter(|_| r.is("unknown") && internal != Some(c)) {
                if let Some(done) = item.prep.as_ref().filter(|p| p.weight.is_none() || p.volumes.iter().any(|s| matches!(s, Step::Flask(_)))).and_then(|p| p.content(&q.name, v)) {
                    claimed[c] = done["percent_of_label"].as_f64();
                    amount["prepared"] = done;
                }
            }
            if mode != Bracketing::None && !r.is("blank") {
                let (a, b) = beside_of[c][n];
                amount["bracket"] = json!({ "before": a.map(|s| ids(&sets[s])), "after": b.map(|s| ids(&sets[s])) });
            }
            amounts.push(amount);
            row[c] = value;
            if r.known() {
                let l = limits;
                // Resolution counts towards the nearer neighbour, on whichever side it is.
                let sides = [(k > 0).then(|| p.resolution), peaks.get(k + 1).map(|q| q.resolution)];
                if sides.iter().any(Option::is_some) {
                    let worst = sides.into_iter().flatten().collect::<Option<Vec<f64>>>().map(|v| v.into_iter().fold(f64::MAX, f64::min));
                    check(&q.name, "Resolution", worst, l.min_resolution, true);
                }
                let fronts = p.tailing.is_some_and(|t| t < 1.0);
                check(&q.name, "Tailing", p.tailing, if fronts { l.min_tailing } else { l.max_tailing }, fronts);
                check(&q.name, "Plates", p.plates, l.min_plates, true);
                // A computed trace has no noise to speak of, and then there is nothing to test.
                if p.signal_to_noise.is_some() || p.noise_widths.is_none() {
                    check(&q.name, "Signal to noise", p.signal_to_noise, l.min_signal_to_noise, true);
                } else if l.min_signal_to_noise.is_some() {
                    untested.push(json!({ "run": item.id, "compound": q.name, "check": "Signal to noise", "why": "this trace has no noise to measure" }));
                }
                if left_out || internal == Some(c) || l.max_error_percent.is_none() {
                } else if error.is_some() || holds.is_some_and(|a| a > 0.0) && has_standards && (r.is("check") || f.is_some()) {
                    check(&q.name, "Error %", error, l.max_error_percent, false);
                } else if let (Some(v), Some(f), true) = (value, f, r.is("check") && holds == Some(0.0)) {
                    // An error in percent of nothing cannot be worked out. Less than the lowest standard is as good as none.
                    check(&q.name, "None expected", Some(v.max(0.0)), Some(f.low), false);
                } else if holds.is_none_or(|a| a > 0.0 && !has_standards) {
                    let why = if holds.is_none() { "no amount is stated for it" } else { "there is no standard to compare with" };
                    untested.push(json!({ "run": item.id, "compound": q.name, "check": "Error %", "why": why }));
                }
            }
        }

        // ---- Related substances ----
        let mut related = None;
        if let Some(q) = m.related.as_ref().filter(|_| r.is("unknown")) {
            let is_reference = |r: &Row| q.against == related::Against::Reference && q.reference.as_ref().is_some_and(|w| r.name().trim().eq_ignore_ascii_case(w.sample.trim()));
            if !is_reference(r) {
                let main = m.compounds.iter().position(|c| c.name == q.main).unwrap_or(0);
                let used: Vec<&Row> = rows.iter().filter(|r| is_reference(r)).collect();
                let v: Vec<f64> = used.iter().filter_map(|r| plain(r, main)).filter(|v| *v > 0.0).collect();
                // One of them without the peak spoils the solution, not only its own injection.
                let reference = (!v.is_empty() && v.len() == used.len()).then(|| (mean(&v), used.iter().filter_map(|r| r.peaks[r.matches.peaks[main]?].signal_to_noise).reduce(f64::min)));
                let blanks: Vec<(&str, &[Peak])> = rows.iter().filter(|b| b.is("blank") && alike(b, r)).map(|r| (r.name(), &r.peaks[..])).collect();
                let mut table = related::table(q, &m.compounds, &related::Sample { peaks, found: &r.matches.peaks, blanks: &blanks, reference, height, internal, along });
                let other: Vec<&str> = rows.iter().filter(|b| b.is("blank") && !alike(b, r)).map(Row::name).collect();
                if !other.is_empty() {
                    let text = format!("The blank{} {} {} on another channel or in another unit, so nothing here was set against {}", if other.len() == 1 { "" } else { "s" }, joined(&other), if other.len() == 1 { "was recorded" } else { "were recorded" }, if other.len() == 1 { "it" } else { "them" });
                    if let Some(n) = table["notes"].as_array_mut() { n.push(json!(text)) }
                    if blanks.is_empty() { look[n].push(Cause::new(text, vec![])) }
                }
                let over: Vec<String> = table["peaks"].as_array().into_iter().flatten().filter(|p| p["pass"] == false).map(|p| format!("{} at {}%", p["compound"].as_str().map_or_else(|| format!("the peak at {:.2} {along}", p["retention_min"].as_f64().unwrap_or(0.0)), String::from), digits(p["rounded"].as_f64().unwrap_or(0.0)))).chain((table["total_pass"] == false).then(|| format!("all together at {}%", digits(table["total_rounded"].as_f64().unwrap_or(0.0))))).collect();
                if !over.is_empty() {
                    look[n].push(Cause::new(format!("Impurities above the limit: {}", over.join(", ")), vec![]));
                }
                if let Some(p) = table["problem"].as_str() {
                    problems.push(json!({ "run": item.id, "problem": format!("Related substances: {p}") }));
                    bad[n].push(Cause::new(format!("Related substances: {p}"), vec![]));
                    tally.add(false);
                }
                for p in table["peaks"].as_array().into_iter().flatten().filter(|p| p["pass"].is_boolean()) {
                    let name = p["compound"].as_str().map_or_else(|| format!("Peak at {:.3} {along}", p["retention_min"].as_f64().unwrap_or(0.0)), String::from);
                    tally.add(p["pass"] == true);
                    checks.push(json!({ "compound": name, "check": "Impurity %", "value": p["rounded"], "limit": p["limit"], "at_least": false, "pass": p["pass"] }));
                }
                if table["total_pass"].is_boolean() {
                    tally.add(table["total_pass"] == true);
                    checks.push(json!({ "compound": "All impurities", "check": "Total %", "value": table["total_rounded"], "limit": table["total_limit"], "at_least": false, "pass": table["total_pass"] }));
                }
                related = Some(table);
            }
        }

        // ---- What stands out about this run ----
        if r.is("unknown") {
            let mut others: Vec<f64> = hold.iter().filter(|h| h.0 != n).map(|h| h.1).collect();
            others.sort_by(f64::total_cmp);
            let own = everything(r);
            if others.len() >= 3 && own < EMPTY * others[others.len() / 2] {
                let text = format!("All peaks together hold {:.1}% of what the other samples usually do. The injection may have failed", 100.0 * own / others[others.len() / 2]);
                look[n].push(Cause::new(text.clone(), vec![]));
                notes.push(text);
            }
        }
        if let (Some(i), Some(usual), Some([low, high])) = (internal.filter(|_| r.is("unknown")), beside, limits.internal_range_percent) {
            if let Some(part) = plain(r, i).zip(inside(r)).map(|(y, a)| 100.0 * y / a / usual).filter(|v| !(low..=high).contains(&v)) {
                look[n].push(Cause::new(format!("The internal standard {} answers with {part:.0}% of what it does in the standards. {low:.0} to {high:.0}% is allowed", m.compounds[i].name), vec![]));
            }
        }
        values.push(row);
        claims.push(claimed);
        let mut out = json!({ "id": item.id, "file": r.run.file, "sample": r.name(), "role": r.role, "sha256": r.run.sha256, "noise": noise(&r.run.signals[r.signal].values), "notes": notes, "peaks": peaks, "amounts": amounts, "checks": checks });
        // Which points were bridged, counted from 0, so that a picture need not make room for them.
        let odd = strays(&r.run.signals[r.signal]);
        if !odd.is_empty() {
            out["strays"] = json!(odd);
        }
        if let Some(d) = item.dilution {
            out["dilution"] = json!(d);
        }
        if !r.done.is_empty() {
            out["edits"] = json!(r.done);
        }
        if let Some(t) = related {
            out["related"] = t;
        }
        if let Some((c, sum)) = item.prep.as_ref().and_then(Prep::concentration).filter(|_| r.known()) {
            out["prepared"] = json!({ "amount": c, "sum": sum });
        }
        runs.push(out);
    }

    // ---- Repeats ----
    // Injections of the same thing: samples by name, standards and checks by what they hold.
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate().filter(|(_, r)| !r.is("blank")) {
        let what = if r.is("unknown") { r.name().trim().to_lowercase() } else { format!("{:?}", (0..m.compounds.len()).filter(|c| internal != Some(*c)).map(|c| given(r, c)).collect::<Vec<_>>()) };
        groups.entry(format!("{} {what}", r.role)).or_default().push(i);
    }
    let copy = |a: &Row, b: &Row| {
        let (x, y) = (&a.run.signals[a.signal], &b.run.signals[b.signal]);
        !a.run.sha256.is_empty() && !b.run.sha256.is_empty() && x.start_min == y.start_min && x.step_min == y.step_min && x.values == y.values
    };
    let flat = |r: &Row| { let v = &r.run.signals[r.signal].values; v.iter().all(|y| *y == v[0]) };
    let twins: Vec<Option<usize>> = rows.iter().enumerate().map(|(n, r)| (!r.is("blank") && !flat(r)).then(|| rows[..n].iter().position(|s| s.role == r.role && copy(r, s))).flatten()).collect();
    let mut repeats = vec![];
    let mut loose: Vec<Cause> = vec![];
    let mut shaky: Vec<Cause> = vec![];
    for list in groups.values().filter(|g| g.len() > 1) {
        let known = rows[list[0]].known();
        for (c, q) in m.compounds.iter().enumerate().filter(|(c, _)| internal != Some(*c)) {
            // What was left out of the curve by hand stays out here too.
            let list: Vec<usize> = list.iter().copied().filter(|i| !(rows[*i].is("standard") && rows[*i].item.skip.contains(&q.name))).collect();
            if list.len() < 2 {
                continue;
            }
            // Standards show how well the instrument repeats, and that is a matter of the response. An
            // amount and an area never go into one mean.
            let amount = !known && curves[c]["points"].as_array().is_some_and(|p| !p.is_empty());
            let (y, a): (Vec<f64>, Vec<f64>) = (list.iter().filter_map(|&i| response(&rows[i], c)).collect(), list.iter().filter_map(|&i| values[i][c]).collect());
            let v = if amount { &a } else { &y };
            if y.is_empty() {
                continue;
            }
            let spread = |v: &[f64]| (v.len() > 1).then(|| (mean(v), 100.0 * deviation(v) / mean(v))).filter(|s| s.0 > 0.0);
            let middle = |v: &[f64]| (!v.is_empty()).then(|| mean(v));
            let missing = list.len() - v.len();
            let rsd = spread(v).map(|s| s.1);
            let copied = list.iter().filter(|i| twins[**i].is_some_and(|t| list.contains(&t))).count();
            let ok = limits.max_rsd_percent.map(|l| tally.add(missing == 0 && copied == 0 && rsd.is_some_and(|r| r <= l)));
            let mut said = vec![];
            if missing > 0 {
                said.push(format!("{missing} of {} {} no {}", list.len(), if missing == 1 { "has" } else { "have" }, if amount { "amount" } else { "response" }));
            }
            if !amount && !known && list.iter().any(|&i| rows[i].item.dilution.unwrap_or(1.0) != rows[list[0]].item.dilution.unwrap_or(1.0)) {
                said.push("These were not diluted alike, so their responses differ for that reason too".into());
            }
            if copied > 0 {
                said.push(format!("{copied} of {} {} a copy of another, so this says nothing about how well the instrument repeats", list.len(), if copied == 1 { "is" } else { "are each" }));
            }
            if ok == Some(false) && (copied == 0 || missing > 0) {
                let text = format!("Repeats of {} spread by {}", q.name, rsd.map_or("an unknown amount, because one is missing".into(), |r| format!("{r:.2}%")));
                if rows[list[0]].is("standard") {
                    loose.push(Cause::new(format!("Standards: {}", text.to_lowercase().replacen(&q.name.to_lowercase(), &q.name, 1)), vec![c]));
                } else {
                    if rows[list[0]].is("check") {
                        shaky.push(Cause::new(format!("Checks: {}", text.to_lowercase().replacen(&q.name.to_lowercase(), &q.name, 1)), vec![c]));
                    }
                    list.iter().for_each(|&i| look[i].push(Cause::new(text.clone(), vec![c])));
                }
            }
            repeats.push(json!({
                "compound": q.name, "runs": list.iter().map(|&i| rows[i].item.id).collect::<Vec<_>>(), "count": v.len(), "injections": list.len(), "missing": missing,
                "mean": middle(v), "rsd_percent": rsd, "of": if amount { "amount" } else { "response" }, "response_mean": middle(&y), "response_rsd_percent": spread(&y).map(|s| s.1),
                "amount_mean": middle(&a), "amount_rsd_percent": spread(&a).map(|s| s.1), "notes": said, "pass": ok,
            }));
        }
    }

    // Places and widths in minutes say nothing about a run in millilitres, nor areas in mAU about one in AU.
    let known: Vec<usize> = (0..rows.len()).filter(|n| rows[*n].is("unknown")).collect();
    for (n, r) in rows.iter().enumerate().filter(|(_, r)| !fits(r)) {
        tally.add(false);
        let theirs = &r.run.signals[r.signal];
        let text = if theirs.axis.as_ref() == ours {
            format!("measured in {}, while the {} was measured in {}. Areas in one cannot be set against areas in the other, so no compounds were looked for. Export all runs in the same unit", theirs.units, if has_standards { "first standard" } else { "first run" }, head.map_or("", |h| &h.units))
        } else {
            format!("measured in {}, while the method counts in {along}. Its peaks were found with automatic settings, and no compounds were looked for", theirs.along())
        };
        problems.push(json!({ "run": r.item.id, "problem": text }));
        bad[n].push(Cause::new(format!("It was {text}"), vec![]));
        if r.known() {
            known.iter().for_each(|k| look[*k].push(Cause { text: format!("{} was measured in another unit, so it does not count", r.name()), of: vec![], shown: Some((n + 1, "Unit".into())) }));
        }
    }
    // A copy of a standard always agrees with it, so as a check it proves nothing.
    for (n, r) in rows.iter().enumerate().filter(|(_, r)| r.is("check")) {
        let Some(first) = rows.iter().find(|s| s.is("standard") && copy(r, s)) else { continue };
        tally.add(false);
        let text = format!("holds exactly the same data as the standard {}, so it proves nothing", first.name());
        problems.push(json!({ "run": r.item.id, "problem": text }));
        for (k, _) in rows.iter().enumerate().filter(|(_, r)| r.is("unknown")) {
            look[k].push(Cause { text: format!("Check {} {text}", r.name()), of: vec![], shown: Some((n + 1, "Same data".into())) });
        }
    }
    // Nor are two copies of one injection two measurements. They repeat perfectly, and mean nothing.
    for (n, r) in rows.iter().enumerate() {
        let Some(first) = twins[n] else { continue };
        tally.add(false);
        let text = format!("holds exactly the same data as {}, so it is not a second measurement", if rows[first].name() == r.name() { format!("run {}", first + 1) } else { format!("{}, run {}", rows[first].name(), first + 1) });
        problems.push(json!({ "run": r.item.id, "problem": text }));
        for (k, other) in [(n, first), (first, n)] {
            // The first of many copies says it once.
            if r.is("unknown") && (k == n || !look[k].iter().any(|c| c.shown.as_ref().is_some_and(|s| s.1 == "Same data"))) { look[k].push(Cause { text: format!("It holds exactly the same data as run {}, so the two are one measurement", other + 1), of: vec![], shown: Some((other + 1, "Same data".into())) }) }
        }
    }
    if let Some(first) = &channel {
        for (n, r) in rows.iter().enumerate().filter(|(_, r)| !r.is("blank") && fits(r) && !on(r)) {
            tally.add(false);
            let text = format!("measured on {}, while the first standard was measured on {first}", trace(r));
            problems.push(json!({ "run": r.item.id, "problem": text }));
            bad[n].push(Cause::new(format!("It was {text}"), vec![]));
            if r.known() {
                known.iter().for_each(|k| look[*k].push(Cause { text: format!("{} was {text}, so it does not count", r.name()), of: vec![], shown: Some((n + 1, "Channel".into())) }));
            }
        }
    }

    // ---- A word on every sample ----
    let place = |name: &str| m.compounds.iter().position(|c| c.name == name);
    // The compounds that can have an amount at all. Without any standard, all of them count.
    let held: Vec<usize> = (0..m.compounds.len()).filter(|c| internal != Some(*c)).collect();
    let measured: Vec<usize> = held.iter().copied().filter(|c| curves[*c]["points"].as_array().is_some_and(|p| !p.is_empty())).collect();
    let measured = if measured.is_empty() { held } else { measured };
    let failed_in = |at: usize, run: &Value, hard: bool| -> Vec<Cause> {
        let mut by: BTreeMap<(String, &str), Vec<&str>> = BTreeMap::new();
        for c in run["checks"].as_array().into_iter().flatten().filter(|c| c["pass"] == false) {
            let what = c["check"].as_str().unwrap_or("");
            if matches!(what, "Error %" | "Found" | "None expected") == hard {
                by.entry((match what { "Error %" => "too far from the stated amount".into(), "Found" => "not found".into(), "None expected" => "found where none is stated".into(), w => format!("{} outside the limit", w.to_lowercase()) }, what)).or_default().push(c["compound"].as_str().unwrap_or(""));
            }
        }
        // A name that is no compound of the method speaks against the whole run.
        by.into_iter().map(|((words, what), who)| Cause { shown: Some((at + 1, what.into())), ..Cause::new(format!("{}, {words}", joined(&who)), who.iter().map(|w| place(w)).collect::<Option<Vec<_>>>().unwrap_or_default()) }).collect()
    };
    let faults: Vec<[Vec<Cause>; 2]> = runs.iter().enumerate().map(|(k, r)| [failed_in(k, r, true), failed_in(k, r, false)]).collect();
    let check_groups: Vec<Vec<usize>> = {
        let swapped: Vec<&str> = roles.iter().map(|r| match *r { "check" => "standard", "standard" => "unknown", r => r }).collect();
        sets_of(&swapped)
    };
    if rows.iter().any(Row::known) {
        for n in (0..rows.len()).filter(|n| rows[*n].is("unknown")) {
            // Standards serve the whole sequence, or their own bracket.
            let (a, b) = sides[n];
            let serving: Vec<usize> = if mode == Bracketing::Each {
                let mut near: Vec<usize> = beside_of.iter().map(|s| s[n]).chain([(a, b)]).flat_map(|(a, b)| [a, b]).flatten().collect();
                near.sort_unstable();
                near.dedup();
                near.iter().flat_map(|s| sets[*s].clone()).collect()
            } else { sets.concat() };
            let (before, after) = between(&check_groups, n);
            let near: Vec<usize> = [before, after].iter().flatten().flat_map(|s| check_groups[*s].clone()).collect();
            for (list, what) in [(serving, "Standard"), (near, "Check")] {
                for k in list {
                    let name = rows[k].name();
                    // "Check 10 mg/L" says already what it is.
                    let name = if name.to_lowercase().starts_with(&what.to_lowercase()) { name.to_string() } else { format!("{what} {name}") };
                    let named = |c: &Cause| Cause { text: format!("{name}: {}", c.text), ..c.clone() };
                    bad[n].extend(faults[k][0].iter().map(named));
                    look[n].extend(faults[k][1].iter().map(named));
                }
            }
            bad[n].extend(loose.iter().cloned());
            look[n].extend(shaky.iter().cloned());
            if mode != Bracketing::None && has_standards && (a.is_none() || b.is_none()) {
                bad[n].push(Cause::new(format!("There is no standard {} it, so nothing shows that the instrument held", if a.is_none() { "before" } else { "after" }), vec![]));
            } else if mode != Bracketing::None && has_standards {
                for c in measured.iter().copied() {
                    let (a, b) = beside_of[c][n];
                    if a.is_none() || b.is_none() {
                        bad[n].push(Cause::new(format!("The standard {} it was left out for {}, so nothing shows that the instrument held", if a.is_none() { "before" } else { "after" }, m.compounds[c].name), vec![c]));
                    }
                }
            }
            if let Some(i) = internal.filter(|i| rows[n].matches.peaks[*i].is_none() && has_standards && !runs[n]["amounts"].as_array().into_iter().flatten().any(|a| a["note"] == "internal standard not found")) {
                bad[n].push(Cause::new(format!("The internal standard {} was not found", m.compounds[i].name), vec![]));
            }
            for (c, q) in m.compounds.iter().enumerate() {
                let bracket = (mode == Bracketing::Each).then(|| own[c].get(&beside_of[c][n])).flatten();
                let own_problem = bracket.and_then(|k| k.problem.clone());
                // Of several brackets only the one this sample stands in speaks against it.
                let short = |k: &Curved| limits.min_r2.zip(k.fit.as_ref().and_then(|f| f.r2)).is_some_and(|(l, r)| r < l);
                let failed = curves[c]["pass"] == false && bracket.is_none_or(|k| k.fit.is_none() || short(k));
                if failed || own_problem.is_some() && !curves[c]["points"].as_array().is_some_and(Vec::is_empty) {
                    let why = own_problem.or(curves[c]["problem"].as_str().map(String::from)).unwrap_or_else(|| "its curve does not meet the limit".into());
                    bad[n].push(Cause::new(if why.starts_with(&q.name) { why } else { format!("{}: {why}", q.name) }, vec![c]));
                }
                // What the blanks hold of it, against what this sample does.
                if c == 0 && limits.max_blank_percent.is_some() && rows.iter().any(|r| r.is("blank") && !alike(r, &rows[n])) {
                    look[n].push(Cause::new("A blank could not be set against this sample, because it was measured in another unit or on another channel".into(), vec![]));
                }
                let most = rows.iter().filter(|r| r.is("blank") && alike(r, &rows[n])).filter_map(|r| plain(r, c)).fold(0.0, f64::max);
                if let (Some(y), Some(l)) = (plain(&rows[n], c).filter(|y| *y > 0.0), limits.max_blank_percent.filter(|_| internal != Some(c))) {
                    if 100.0 * most / y > l {
                        look[n].push(Cause::new(format!("A blank holds {:.0}% as much {} as this sample", 100.0 * most / y, q.name), vec![c]));
                    }
                }
                let note = runs[n]["amounts"][c]["note"].as_str().unwrap_or("");
                if matches!(note, "above highest standard" | "does not fit the curve" | "outside 80 to 120% of the standard") {
                    look[n].push(Cause::new(format!("{} is {}", q.name, note.replace("above highest", "above the highest").replace("does not fit", "off")), vec![c]));
                }
                if matches!(note, "below detection limit" | "below lowest standard" | "below quantitation limit") {
                    let below = runs[n]["amounts"][c]["amount"].as_f64().is_some_and(|v| v < 0.0);
                    look[n].push(Cause::new(if below { format!("{} comes out below zero, which no sample holds. Read it as less than the lowest standard", q.name) } else { format!("{} is {}", q.name, note.replace("below ", "below the ")) }, vec![c]));
                }
                if note == OTHER_WAY {
                    bad[n].push(Cause::new(format!("{} points the other way than in the standards, one up and one down, so this is not the same thing and has no amount", q.name), vec![c]));
                }
                // The amount rests on a size that is known to be off.
                let off: Vec<&str> = runs[n]["amounts"][c]["flags"].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|f| WRONG_SIZE.iter().find(|(start, _)| f.starts_with(start))).map(|w| w.1).collect();
                if let Some(why) = off.first() {
                    look[n].push(Cause::new(if internal == Some(c) { format!("The internal standard {} {why}. Every amount is divided by it", q.name) } else { format!("{} {why}", q.name) }, vec![c]));
                }
                if note == "internal standard not found" {
                    bad[n].push(Cause::new(format!("The internal standard was not found, so there is no amount of {}", q.name), vec![c]));
                }
            }
            for (name, percent, over) in &drifted {
                if *over {
                    bad[n].push(Cause::new(format!("The standards of {name} drift by {percent:+.1}%, more than allowed"), place(name).into_iter().collect()));
                } else if limits.max_drift_percent.is_none() && mode != Bracketing::Each && percent.abs() >= DRIFT {
                    look[n].push(Cause::new(format!("The standards of {name} drift by {percent:+.1}% and nothing takes it out"), place(name).into_iter().collect()));
                }
            }
            // A fault of one compound says nothing about the others. A fault of the internal standard does.
            let all = |of: &[usize]| of.is_empty() || of.iter().any(|c| internal == Some(*c));
            let whole = bad[n].iter().any(|b| all(&b.of));
            let lost = |c: usize| whole || bad[n].iter().any(|b| b.of.contains(&c));
            let rest = if look[n].is_empty() { "usable" } else { "look" };
            let state = if bad[n].is_empty() { rest } else if measured.iter().all(|c| lost(*c)) { "not usable" } else { "partly usable" };
            let (mut reasons, mut causes): (Vec<&str>, Vec<Value>) = (vec![], vec![]);
            for (hard, b) in bad[n].iter().map(|b| (true, b)).chain(look[n].iter().map(|b| (false, b))) {
                if reasons.contains(&b.text.as_str()) {
                    continue;
                }
                reasons.push(&b.text);
                // The same in parts, so that whoever shows one amount can say what bears on that one.
                let mut v = json!({ "text": b.text, "hard": hard, "compounds": if all(&b.of) { vec![] } else { b.of.iter().map(|c| m.compounds[*c].name.as_str()).collect() } });
                if let Some((place, check)) = &b.shown {
                    (v["place"], v["check"]) = (json!(place), json!(check));
                }
                causes.push(v);
            }
            runs[n]["verdict"] = json!({ "state": state, "reasons": reasons });
            runs[n]["causes"] = json!(causes);
            if state == "partly usable" {
                runs[n]["verdict"]["not_usable"] = json!((0..m.compounds.len()).filter(|c| lost(*c)).map(|c| &m.compounds[c].name).collect::<Vec<_>>());
                runs[n]["verdict"]["others"] = json!(rest);
            }
        }
    }

    let mut out = json!({ "engine": crate::VERSION, "runs": runs, "curves": curves, "repeats": repeats, "problems": problems, "untested": untested, "not_tested": untested.len() });
    if !drifts.is_empty() {
        out["drift"] = json!(drifts);
    }
    if let Some(u) = &m.uniformity {
        let c = m.compounds.iter().position(|c| c.name == u.compound).unwrap_or(0);
        let runs_of = out["runs"].as_array().cloned().unwrap_or_default();
        let all: Vec<(usize, Option<f64>)> = rows.iter().enumerate().filter(|(_, r)| r.is("unknown") && r.item.prep.as_ref().is_some_and(|p| p.weight.is_none() && (p.label_claim.is_some() || p.label_claims.contains_key(&u.compound)))).map(|(n, _)| (n, claims[n][c])).collect();
        let units: Vec<(u32, f64)> = all.iter().filter_map(|(n, v)| Some((rows[*n].item.id, (*v)?))).collect();
        let mut v = acceptance(&units.iter().map(|u| u.1).collect::<Vec<_>>(), u.target_percent);
        // A unit without a result is a unit with a question. To leave it out would pass a batch on the
        // units that went well, and to count a copy would pass it on one.
        let named = |which: Vec<usize>| { let some: Vec<&str> = which.iter().take(3).map(|n| rows[*n].name()).collect(); if which.len() > 3 { format!("{} and {} more", some.join(", "), which.len() - 3) } else { joined(&some) } };
        let missing: Vec<usize> = all.iter().filter(|a| a.1.is_none()).map(|a| a.0).collect();
        let copies: Vec<usize> = all.iter().filter(|a| twins[a.0].is_some_and(|t| all.iter().any(|b| b.0 == t))).map(|a| a.0).collect();
        // Nor does an amount count that the program itself calls unusable.
        let void: Vec<usize> = all.iter().map(|a| a.0).filter(|n| { let v = &runs_of[*n]["verdict"]; v["state"] == "not usable" || v["not_usable"].as_array().is_some_and(|l| l.iter().any(|x| *x == u.compound)) }).collect();
        let stop = if !missing.is_empty() {
            Some((format!("{} of {} units {} no amount of {} ({}). Without {} the test cannot be judged", missing.len(), all.len(), if missing.len() == 1 { "has" } else { "have" }, u.compound, named(missing.clone()), if missing.len() == 1 { "it" } else { "them" }), &missing))
        } else if !copies.is_empty() {
            Some((format!("{} of {} units hold the data of another one ({}), and one injection is one unit. The test cannot be judged", copies.len(), all.len(), named(copies.clone())), &copies))
        } else if !void.is_empty() {
            Some((format!("The amount of {} is not usable in {} of {} units ({}). The test cannot be judged on them", u.compound, void.len(), all.len(), named(void.clone())), &void))
        } else { None };
        if all.is_empty() {
            v["problem"] = json!("No run here is a unit. Give each tablet or capsule what its label says it holds, as label_claim in its preparation, and no weight");
        }
        if let Some((text, which)) = stop {
            v = json!({ "units": all.len(), "problem": text, "pass": tally.add(false), "without": which.iter().map(|n| rows[*n].item.id).collect::<Vec<_>>() });
        }
        v["compound"] = json!(u.compound);
        v["runs"] = json!(units.iter().map(|u| json!({ "run": u.0, "percent_of_label": u.1 })).collect::<Vec<_>>());
        if v["problem"].is_null() {
            v["pass"] = json!(tally.add(v["verdict"] == "pass"));
        }
        out["uniformity"] = v;
    }
    (out["passed"], out["failed"]) = (json!(tally.passed), json!(tally.failed));
    Ok(out)
}
