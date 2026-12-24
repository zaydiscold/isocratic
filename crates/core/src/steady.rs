//! How far a result can be trusted, and why it is what it is.
//!
//! Nothing is measured here. Every other answer comes from `Engine::process` with one thing in the
//! batch changed, so what is shown as an alternative is what the app would give if that choice were made.
use crate::{calibrate::{fit, Curve, Fit, Weight}, engine::Engine, integrate::Peak, model::Signal};
use serde_json::{json, Value};

/// Answers the operations of this part, or nothing when `op` is not one of them.
pub fn call(engine: &mut Engine, op: &str, params: &Value, _data: &[u8]) -> Option<Result<Value, String>> {
    match op {
        "steady" => Some(steady(engine, params)),
        "explain" => Some(explain(engine, params)),
        _ => None,
    }
}

/// Peaks are looked for once more with a peak width this much smaller, and once with one this much larger.
const WIDTHS: [f64; 2] = [0.6, 1.7];
/// Largest difference between the three answers, in percent, for the first two words.
const STEADY: f64 = 1.0;
const MOVES: f64 = 5.0;
/// How many sets of settings keep their peaks. Each set holds the peaks of the runs in use.
const KEPT: usize = 6;

/// A sequence with the settings its peaks were found with written down.
struct Case {
    method: Value,
    runs: Vec<Value>,
}

impl Case {
    /// The runs asked for and the standards their amounts come from. Peak widths are taken from the
    /// result on screen when the caller knows them, and measured from the whole sequence otherwise.
    /// `only` holds the runs in question.
    fn new(e: &mut Engine, p: &Value, only: Option<&[Value]>) -> Result<Case, String> {
        let mut method = p.get("method").filter(|m| !m.is_null()).cloned().unwrap_or(json!({}));
        let all = p["runs"].as_array().ok_or("which runs?")?;
        if !method.is_object() || !(method["integration"].is_null() || method["integration"].is_object()) {
            return Err("the method is not an object".into());
        }
        let given = |k: &str| method["integration"][k].as_f64().or(p[k].as_f64());
        let (mut width, mut widening) = (given("peak_width_min"), given("widening"));
        if width.is_none() || widening.is_none() {
            let out = e.call("process", json!({ "method": method, "runs": all, "saved": true }), &[])?;
            (width, widening) = (out["peak_width_min"].as_f64(), out["widening"].as_f64());
        }
        method["integration"]["peak_width_min"] = json!(width);
        method["integration"]["widening"] = json!(widening);
        // One run between two sets of standards keeps them apart, or a bracket would grow. And one run
        // that states its internal standard makes the statement count for all.
        let internal = method["calibration"]["internal"].as_str();
        let (mut apart, mut states) = (false, false);
        let runs = all.iter().filter(|r| {
            let standard = r["role"] == "standard";
            let first = !standard && r["role"] != "blank" && !apart;
            let says = !states && internal.is_some_and(|i| r["amounts"][i].as_f64().is_some_and(|a| a > 0.0));
            let keep = standard || first || says || only.is_none_or(|o| o.contains(&r["id"]));
            apart = !standard && (apart || first);
            states |= says;
            keep
        }).map(light).collect();
        Ok(Case { method, runs })
    }

    /// A run that is measured along another axis than the method, by itself. Nothing in the method
    /// speaks of it but how to part peaks, and whether height counts.
    fn alone(e: &mut Engine, p: &Value, id: &Value) -> Result<Case, String> {
        let run = p["runs"].as_array().into_iter().flatten().find(|r| r["id"] == *id).ok_or("that run is not in the sequence")?;
        let keep = |v: &Value, keys: &[&str]| -> Value { keys.iter().filter(|k| !v[**k].is_null()).map(|k| (k.to_string(), v[*k].clone())).collect::<serde_json::Map<_, _>>().into() };
        let method = json!({ "integration": keep(&p["method"]["integration"], &["overlap", "dips"]), "calibration": keep(&p["method"]["calibration"], &["height"]) });
        Case::new(e, &json!({ "method": method, "runs": [keep(run, &["id", "signal", "sample", "role", "edits"])] }), None)
    }

    fn process(&self, e: &mut Engine) -> Result<Value, String> {
        e.call("process", json!({ "method": self.method, "runs": self.runs, "saved": true }), &[])
    }

    /// The same with a method that finds other peaks. The peaks the app works with stay in memory,
    /// so the next click costs no more than the last one.
    fn aside(&self, e: &mut Engine, method: &Value) -> Result<Value, String> {
        let key = method["integration"].to_string();
        let mut mine = e.aside.iter().position(|a| a.0 == key).map(|i| e.aside.remove(i).1).unwrap_or_default();
        mine.retain(|k, _| e.run(&json!(k.0)).is_ok());
        std::mem::swap(e.found.get_mut(), &mut mine);
        let out = e.call("process", json!({ "method": method, "runs": self.runs, "saved": true }), &[]);
        std::mem::swap(e.found.get_mut(), &mut mine);
        e.aside.push((key, mine));
        if e.aside.len() > KEPT {
            e.aside.remove(0);
        }
        out
    }

    /// The method with every peak width times `by`.
    fn wider(&self, by: f64) -> Value {
        let mut m = self.method.clone();
        for k in ["peak_width_min", "widening"] {
            if let Some(v) = m["integration"][k].as_f64() {
                m["integration"][k] = json!((v * by).min(if k == "widening" { 0.99 } else { f64::MAX }));
            }
        }
        m
    }
}

/// A run without the file it came from, since it is copied for every alternative.
fn light(r: &Value) -> Value {
    r.as_object().map_or(r.clone(), |o| o.iter().filter(|(k, _)| !["data", "also", "vendor", "kept"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())
}

fn row<'a>(out: &'a Value, id: &Value) -> &'a Value {
    out["runs"].as_array().into_iter().flatten().find(|r| r["id"] == *id).unwrap_or(&Value::Null)
}

fn peaks(row: &Value) -> Vec<Peak> {
    serde_json::from_value(row["peaks"].clone()).unwrap_or_default()
}

/// The peak that stands where this one stood, and not where one of its neighbours (`home`) stood.
fn same(list: &[Peak], p: &Peak, home: &[Peak]) -> Option<usize> {
    let far = |q: &Peak| (q.retention_min - p.retention_min).abs();
    let k = (0..list.len()).min_by(|&a, &b| far(&list[a]).total_cmp(&far(&list[b])))?;
    (far(&list[k]) <= p.width_half_min.unwrap_or((p.end_min - p.start_min) / 4.0) / 2.0 && home.iter().all(|h| (list[k].retention_min - h.retention_min).abs() >= far(&list[k]))).then_some(k)
}

/// The amount this peak was given, if it is a compound and has one.
fn amount_of(row: &Value, k: usize) -> Option<f64> {
    row["amounts"].as_array().into_iter().flatten().find(|a| a["peak"] == k)?["amount"].as_f64()
}

/// Whether a remark on a peak speaks against calling its area steady. Standing close to a neighbour
/// does not: that is what the measuring again is for.
fn doubtful(warnings: &[String]) -> Option<&String> {
    warnings.iter().find(|w| !w.starts_with("Not fully separated"))
}

// Steadiness ------------------------------------------------------------

/// Whether the method speaks of this run: whether it is measured along the same axis and in the same
/// unit as the first standard, or as the first run where there is none.
fn follows(e: &Engine, p: &Value, id: &Value) -> bool {
    let list = || p["runs"].as_array().into_iter().flatten();
    let lead = list().find(|r| r["role"] == "standard").or(list().next());
    let trace = |r: &Value| e.trace_of(r["id"].as_u64()? as u32, &r["signal"]);
    match (lead.and_then(trace), list().find(|r| r["id"] == *id).and_then(trace)) {
        (Some(a), Some(b)) => crate::sums::comparable(a, b),
        _ => true,
    }
}

/// One word for each peak of the runs asked for, from three measurements of it.
fn steady(e: &mut Engine, p: &Value) -> Result<Value, String> {
    let asked: Vec<Value> = p["runs"].as_array().ok_or("which runs?")?.iter().map(|r| r["id"].clone()).filter(|id| p["only"].as_array().is_none_or(|o| o.contains(id))).collect();
    let (with, without): (Vec<Value>, Vec<Value>) = asked.iter().cloned().partition(|id| follows(e, p, id));
    let case = Case::new(e, p, Some(&with))?;
    let mut out = each_word(e, &case, &with)?;
    for id in without {
        let one = Case::alone(e, p, &id)?;
        let mut more = each_word(e, &one, std::slice::from_ref(&id))?;
        if let (Some(all), Some(new)) = (out["runs"].as_array_mut(), more["runs"].as_array_mut()) {
            all.append(new);
        }
    }
    // In the order of the sequence, whichever way each was measured.
    if let Some(all) = out["runs"].as_array_mut() {
        all.sort_by_key(|r| asked.iter().position(|id| *id == r["id"]));
    }
    Ok(out)
}

fn each_word(e: &mut Engine, case: &Case, only: &[Value]) -> Result<Value, String> {
    let now = case.process(e)?;
    let again = [case.aside(e, &case.wider(WIDTHS[0]))?, case.aside(e, &case.wider(WIDTHS[1]))?];
    let height = case.method["calibration"]["height"] == true;
    let runs: Vec<Value> = now["runs"].as_array().into_iter().flatten()
        .filter(|r| only.contains(&r["id"]))
        .map(|r| json!({ "id": r["id"], "peaks": words(r, [row(&again[0], &r["id"]), row(&again[1], &r["id"])], height) }))
        .collect();
    Ok(json!({ "runs": runs, "peak_width_min": now["peak_width_min"], "widening": now["widening"] }))
}

fn words(now: &Value, again: [&Value; 2], height: bool) -> Vec<Value> {
    let (home, others) = (peaks(now), again.map(peaks));
    home.iter().enumerate().map(|(k, p)| word(now, k, p, &home, again, &others, height)).collect()
}

fn word(now: &Value, k: usize, p: &Peak, home: &[Peak], again: [&Value; 2], others: &[Vec<Peak>; 2], height: bool) -> Value {
    let size = |p: &Peak| if height { p.height } else { p.area };
    let found = [0, 1].map(|i| same(&others[i], p, home));
    let of = if height { "height" } else { "area" };
    let say = |class: &str, why: String, more: Value| {
        let mut v = json!({ "steady": class, "why": why, "of": of, "value": size(p) });
        if let (Some(v), Some(more)) = (v.as_object_mut(), more.as_object()) {
            v.extend(more.clone());
        }
        v
    };
    if let Some(i) = (0..2).find(|&i| found[i].is_none()) {
        return say("hangs", format!("With {} peak width this peak is not found at all.", ["a narrower", "a wider"][i]), json!({}));
    }
    if !(size(p) > 0.0) {
        return say("hangs", "There is nothing above the baseline here.".into(), json!({}));
    }
    let spread = |v: [f64; 3]| 100.0 * (v.iter().fold(f64::MIN, |a, b| a.max(*b)) - v.iter().fold(f64::MAX, |a, b| a.min(*b))) / v[0].abs();
    let at = |i: usize| found[i].unwrap_or(0);
    let sizes = [size(p), size(&others[0][at(0)]), size(&others[1][at(1)])];
    let (mut of, mut values) = (of, sizes);
    // An amount also moves with the standards, so the one that moves more counts.
    if let Some(a) = amount_of(now, k) {
        let Some((b, c)) = amount_of(again[0], at(0)).zip(amount_of(again[1], at(1))) else {
            return say("hangs", "With another peak width this peak gets no amount, or counts as another compound.".into(), json!({}));
        };
        if a != 0.0 && spread([a, b, c]) >= spread(sizes) {
            (of, values) = ("amount", [a, b, c]);
        }
    }
    let part = spread(values);
    let doubt = doubtful(&p.warnings);
    let class = if !(part < MOVES) { "hangs" } else if part >= STEADY || doubt.is_some() { "moves" } else { "steady" };
    let (low, high) = (values.iter().fold(f64::MAX, |a, b| a.min(*b)), values.iter().fold(f64::MIN, |a, b| a.max(*b)));
    let moved = if part < 0.005 { format!("Looked for with a narrower and a wider peak width, the {of} stays the same.") } else if brief(low) == brief(high) { format!("Looked for with a narrower and a wider peak width, the {of} changes by {}%.", two(part)) } else { format!("Looked for with a narrower and a wider peak width, the {of} runs from {} to {}, {}% apart.", brief(low), brief(high), two(part)) };
    let why = match doubt { Some(w) if part < STEADY => format!("{moved} But the peak carries a warning: {}.", lower(w)), _ => moved };
    json!({ "steady": class, "why": why, "of": of, "value": values[0], "spread_percent": part, "low": low, "high": high })
}

fn lower(t: &str) -> String {
    // Only the first letter. The rest may be a name.
    let mut c = t.trim_end_matches('.').chars();
    c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// What moves it ---------------------------------------------------------

/// Another way to work, and what it gives.
struct Way {
    what: String,
    kind: &'static str,
    method: Value,
    /// Edits to put in place of this run's own.
    edits: Option<Vec<Value>>,
    /// A standard to leave out.
    without: Option<Value>,
    /// Whether it belongs in the range. One that is known to lose area is shown and left out of it.
    counts: bool,
}

struct Target<'a> {
    id: &'a Value,
    compound: Option<&'a str>,
    peak: &'a Peak,
    /// Every peak of its run, itself among them.
    home: &'a [Peak],
    /// "amount", "area" or "height": what the number is.
    of: &'static str,
    value: f64,
}

fn ways(case: &Case, now: &Value, t: &Target, along: &str) -> Vec<Way> {
    let (p, list) = (t.peak, peaks(row(now, t.id)));
    let plain = |what: String, kind: &'static str| Way { what, kind, method: case.method.clone(), edits: None, without: None, counts: true };
    let own: Vec<Value> = case.runs.iter().find(|r| r["id"] == *t.id).and_then(|r| r["edits"].as_array().cloned()).unwrap_or_default();
    let mut out = vec![];
    for (by, word) in WIDTHS.into_iter().zip(["Look for narrower peaks", "Look for wider peaks"]) {
        out.push(Way { method: case.wider(by), ..plain(word.into(), "width") });
    }
    let overlap = |to: &str, what: &str| {
        let mut method = case.method.clone();
        method["integration"]["overlap"] = json!(to);
        Way { method, ..plain(what.into(), "overlap") }
    };
    let touches = p.kind.contains('V');
    if p.kind == "Fit" {
        out.push(overlap("drop", "Cut at the valley, no fitted curves"));
    } else if p.kind == "TT" || p.riders > 0.0 {
        out.push(overlap("drop", "Cut at the valley, with the tail below counted in"));
    } else if !p.manual && (touches || !p.shoulders.is_empty()) {
        out.push(overlap("fit", "Fit curves, no cut"));
    }
    if p.kind != "Fit" {
        out.extend(drawn(&list, p, along).into_iter().map(|(what, kind, edits, counts)| Way { edits: Some(own.iter().cloned().chain(edits).collect()), counts, ..plain(what, kind) }));
    }
    if p.manual {
        // Only the edits that reach into this peak go. The others stand.
        let reaches = |e: &Value| { let at = |k: &str| e[k].as_f64().or(e["at_min"].as_f64()).unwrap_or(f64::NAN); at("start_min") < p.end_min && at("end_min") > p.start_min };
        out.push(Way { edits: Some(own.iter().filter(|e| !reaches(e)).cloned().collect()), ..plain("Without the hand edits here".into(), "edits") });
    }
    let calibrated = t.of == "amount";
    if let Some((curve, own)) = t.compound.filter(|_| calibrated).and_then(|c| Some((curve_named(now, c)?, own_curve(now, t.id, c)?))) {
        for q in curve["points"].as_array().into_iter().flatten().filter(|q| q["skipped"] != true && q["zero"] != true && own.holds(&q["run"])) {
            out.push(Way { without: Some(q["run"].clone()), ..plain(format!("Without {}", name(now, &q["run"])), "standard") });
        }
        let set = |key: &str, to: Value, what: &str, kind: &'static str| {
            let mut method = case.method.clone();
            method["calibration"][key] = to;
            Way { method, ..plain(what.into(), kind) }
        };
        let used = |key: &str, other: &str| case.method["calibration"][key].as_str().unwrap_or(other).to_string();
        for (v, what) in [("linear", "Straight line"), ("linear_zero", "Line through zero"), ("quadratic", "Quadratic curve")] {
            if used("curve", "linear") != v { out.push(set("curve", json!(v), what, "curve")) }
        }
        // Where standards stand in several places, which of them count is a choice as well.
        let each = case.method["calibration"]["bracketing"] == "each";
        let roles: Vec<&str> = case.runs.iter().map(|r| r["role"].as_str().unwrap_or("unknown")).collect();
        if each {
            out.push(set("bracketing", json!("none"), "One curve through all standards", "bracketing"));
        } else if crate::assay::sets_of(&roles).len() > 1 {
            out.push(set("bracketing", json!("each"), "Only the standards before and after it", "bracketing"));
        }
        let one = used("curve", "linear") == "one_point";
        for (v, what) in [("none", "No weighting"), ("1/x", "Weighted 1/x"), ("1/x2", "Weighted 1/x²")] {
            if !one && used("weight", "1/x") != v { out.push(set("weight", json!(v), what, "weight")) }
        }
        let height = case.method["calibration"]["height"] == true;
        out.push(set("height", json!(!height), if height { "Area in place of height" } else { "Height in place of area" }, "response"));
        if case.method["calibration"]["internal"].is_string() {
            out.push(set("internal", Value::Null, "No internal standard", "internal"));
        }
    }
    out
}

/// Other ways to draw the baseline of one peak, as the edits a person would make to get them.
fn drawn(list: &[Peak], p: &Peak, along: &str) -> Vec<(String, &'static str, Vec<Value>, bool)> {
    let Some(k) = list.iter().position(|q| q.start_min == p.start_min && q.retention_min == p.retention_min) else { return vec![] };
    // The peaks that share its baseline.
    let shares = |l: &Peak, r: &Peak| l.end_min == r.start_min && l.kind.ends_with('V') && r.kind.starts_with('V');
    let (mut a, mut b) = (k, k);
    while a > 0 && shares(&list[a - 1], &list[a]) { a -= 1 }
    while b + 1 < list.len() && shares(&list[b], &list[b + 1]) { b += 1 }
    let (from, to) = (list[a].start_min, list[b].end_min);
    let cuts: Vec<f64> = list[a..b].iter().map(|q| q.end_min).collect();
    let set = |from: f64, to: f64, cuts: &[f64]| -> Vec<Value> {
        std::iter::once(json!({ "kind": "set", "start_min": from, "end_min": to })).chain(cuts.iter().map(|c| json!({ "kind": "split", "at_min": c }))).collect()
    };
    let width = p.width_half_min.unwrap_or((p.end_min - p.start_min) / 4.0);
    let d = width / 4.0;
    let bent = p.baseline_curve.is_some();
    let how = if bent { ", drawn straight" } else { "" };
    let mut out = vec![];
    if bent {
        out.push(("Baseline drawn straight".to_string(), "baseline", set(from, to, &cuts), true));
    }
    // An end never goes past a neighbour or into the peak itself.
    let (left, right) = (if a > 0 { list[a - 1].end_min } else { f64::MIN }, list.get(b + 1).map_or(f64::MAX, |q| q.start_min));
    let mut place = |side: &str, at: f64, to_: f64, edits: Vec<Value>, ok: bool| {
        if ok && (to_ - at).abs() > 1e-9 {
            out.push((format!("{side} {} {along} {}{}", if d < 0.002 { brief((to_ - at).abs()) } else { format!("{:.3}", (to_ - at).abs()) }, if to_ < at { "earlier" } else { "later" }, if side == "Cut" { "" } else { how }), if side == "Cut" { "cut" } else { "ends" }, edits, true));
        }
    };
    for by in [-d, d] {
        if a == k {
            let x = (from + by).max(left);
            place("Start", from, x, set(x, to, &cuts), x < p.retention_min - 0.6 * width);
        } else {
            let x = p.start_min + by;
            let moved: Vec<f64> = cuts.iter().map(|c| if *c == p.start_min { x } else { *c }).collect();
            place("Cut", p.start_min, x, set(from, to, &moved), x > list[k - 1].retention_min && x < p.retention_min);
        }
        if b == k {
            let x = (to + by).min(right);
            place("End", to, x, set(from, x, &cuts), x > p.retention_min + 0.6 * width);
        } else {
            let x = p.end_min + by;
            let moved: Vec<f64> = cuts.iter().map(|c| if *c == p.end_min { x } else { *c }).collect();
            place("Cut", p.end_min, x, set(from, to, &moved), x > p.retention_min && x < list[k + 1].retention_min);
        }
    }
    if a < k || k < b {
        out.push(("Baseline up to the valley".into(), "valley", set(p.start_min, p.end_min, &[]), false));
    }
    out
}

/// The curve one run is read from: through every standard, or through those around it.
struct Own {
    fit: Fit,
    /// The standards around it, where only those count.
    around: Option<Vec<Value>>,
}

impl Own {
    fn holds(&self, run: &Value) -> bool {
        self.around.as_ref().is_none_or(|a| a.contains(run))
    }
}

fn curve_named<'a>(out: &'a Value, compound: &str) -> Option<&'a Value> {
    out["curves"].as_array()?.iter().find(|c| c["compound"] == compound)
}

/// The bracket of a curve that this run lies in, where every bracket has a curve of its own.
fn bracket<'a>(out: &'a Value, id: &Value, compound: &str) -> Option<&'a Value> {
    let mine = &row(out, id)["amounts"].as_array()?.iter().find(|a| a["compound"] == compound)?["bracket"];
    curve_named(out, compound)?["brackets"].as_array()?.iter().find(|b| b["before"] == mine["before"] && b["after"] == mine["after"])
}

fn own_curve(out: &Value, id: &Value, compound: &str) -> Option<Own> {
    let curve = curve_named(out, compound)?;
    let read = |f: &Value| serde_json::from_value::<Fit>(f.clone()).ok();
    if curve["brackets"].is_null() {
        return Some(Own { fit: read(&curve["fit"])?, around: None });
    }
    let b = bracket(out, id, compound)?;
    Some(Own { fit: read(&b["fit"])?, around: Some([&b["before"], &b["after"]].into_iter().flat_map(|s| s.as_array().cloned().unwrap_or_default()).collect()) })
}

fn curve_of<'a>(out: &'a Value, compound: &str) -> Option<&'a Value> {
    out["curves"].as_array()?.iter().find(|c| c["compound"] == compound && !c["fit"].is_null())
}

fn name(out: &Value, id: &Value) -> String {
    row(out, id)["sample"].as_str().unwrap_or("a run").to_string()
}

/// The number this way gives, and the peak it belongs to.
fn reading(out: &Value, t: &Target) -> Option<(f64, Peak)> {
    let r = row(out, t.id);
    let mut list = peaks(r);
    let k = same(&list, t.peak, t.home)?;
    let value = match t.of {
        // The peak has to be the same compound still, or it is another number.
        "amount" => r["amounts"].as_array()?.iter().find(|a| a["peak"] == k && a["compound"].as_str() == t.compound)?["amount"].as_f64()?,
        "height" => list[k].height,
        _ => list[k].area,
    };
    Some((value, list.swap_remove(k)))
}

fn moves(e: &mut Engine, case: &Case, now: &Value, t: &Target, along: &str) -> Value {
    let mut list = vec![];
    for w in ways(case, now, t, along) {
        let mut other = Case { method: case.method.clone(), runs: case.runs.clone() };
        for r in &mut other.runs {
            if let Some(edits) = w.edits.as_ref().filter(|_| r["id"] == *t.id) {
                r["edits"] = json!(edits);
            }
            if w.without.as_ref() == Some(&r["id"]) {
                let mut skip = r["skip"].as_array().cloned().unwrap_or_default();
                skip.push(json!(t.compound));
                r["skip"] = json!(skip);
            }
        }
        let out = if w.method["integration"] == case.method["integration"] { other.method = w.method; other.process(e) } else { other.aside(e, &w.method) };
        // A curve that these standards cannot carry is no choice.
        let Ok(out) = out else { continue };
        if t.of == "amount" && t.compound.is_none_or(|c| own_curve(&out, t.id, c).is_none()) {
            continue;
        }
        let got = reading(&out, t);
        // Curves that do not describe the trace leave the cut as it was.
        if w.kind == "overlap" && got.as_ref().is_some_and(|g| g.1.kind == t.peak.kind) {
            continue;
        }
        let mut v = json!({ "what": w.what, "kind": w.kind, "counts": w.counts, "value": got.as_ref().map(|g| g.0), "change_percent": got.as_ref().filter(|_| t.value != 0.0).map(|g| 100.0 * (g.0 / t.value - 1.0)) });
        if let Some((_, p)) = got.filter(|_| ["baseline", "ends", "cut", "valley", "edits", "width", "overlap"].contains(&w.kind)) {
            // Enough to draw it: the line under the peak, and where it was cut.
            v["baseline"] = json!(p.baseline_curve.clone().unwrap_or(vec![[p.start_min, p.baseline[0]], [p.end_min, p.baseline[1]]]));
            v["cuts"] = json!([p.kind.starts_with('V').then_some(p.start_min), p.kind.ends_with('V').then_some(p.end_min)].into_iter().flatten().collect::<Vec<_>>());
            if let Some(o) = p.outline { v["outline"] = json!(o) }
        }
        list.push(v);
    }
    let size = |v: &Value| v["change_percent"].as_f64().map_or(f64::MAX, f64::abs);
    list.sort_by(|a, b| size(b).total_cmp(&size(a)));
    let all = || list.iter().filter(|v| v["counts"] == true).filter_map(|v| v["value"].as_f64()).chain([t.value]);
    json!({ "low": all().fold(f64::MAX, f64::min), "high": all().fold(f64::MIN, f64::max), "ways": list })
}

/// The word is about measuring the peak. When the curve would move the amount much further, that
/// has to stand beside it.
fn curve_moves(out: &Value) -> Option<String> {
    let far = out["moves"]["ways"].as_array()?.iter().find(|w| ["standard", "curve", "weight", "bracketing"].contains(&w["kind"].as_str().unwrap_or("")))?;
    let by = far["change_percent"].as_f64().filter(|c| c.abs() >= MOVES)?;
    Some(format!("The curve moves it further than the peak does: {} would change the amount by {}{}%.", lower(far["what"].as_str()?), if by < 0.0 { "−" } else { "+" }, two(by.abs())))
}

// Why it is what it is --------------------------------------------------

/// A number as it is written in the sums. Nine digits, so that working from what is printed gives
/// the same result.
fn full(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let size = libm::log10(v.abs()).floor() as i32;
    if !(-6..12).contains(&size) {
        return format!("{v:.8e}");
    }
    let t = format!("{v:.*}", (8 - size).max(0) as usize);
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').into() } else { t }
}
/// Four digits, for a sentence.
fn brief(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let size = libm::log10(v.abs()).floor() as i32;
    if size < -5 { format!("{v:.3e}") } else { format!("{v:.*}", (3 - size).max(0) as usize) }
}
fn two(v: f64) -> String {
    if v < 0.005 { "under 0.01".into() } else if v < 0.1 { format!("{v:.2}") } else { format!("{v:.1}") }
}
/// The value as printed. The sums go on from here, so what is on paper is what was worked with.
fn printed(v: f64) -> f64 {
    full(v).parse().unwrap_or(v)
}
fn signed(v: f64) -> String {
    format!("{} {}", if v < 0.0 { "−" } else { "+" }, full(v.abs()))
}
/// The same with a real minus sign, for a sentence.
fn said(v: f64) -> String {
    if v < 0.0 { format!("−{}", full(-v)) } else { full(v) }
}
fn paren(v: f64) -> String {
    if v < 0.0 { format!("(−{})", full(-v)) } else { full(v) }
}

fn explain(e: &mut Engine, p: &Value) -> Result<Value, String> {
    let id = p["run"].clone();
    let run = e.run(&id)?.clone();
    if !p["runs"].as_array().into_iter().flatten().any(|r| r["id"] == id) {
        return Err("that run is not in the sequence".into());
    }
    let mut case = if follows(e, p, &id) { Case::new(e, p, Some(std::slice::from_ref(&id)))? } else if p["compound"].is_string() {
        return Err(format!("{} is not measured along the same axis and in the same unit as the method, so no compound is looked for in it. Give the place of a peak instead", run.file));
    } else { Case::alone(e, p, &id)? };
    if case.method["calibration"].is_null() { case.method["calibration"] = json!({}) }
    let now = case.process(e)?;
    let r = row(&now, &id).clone();
    let list = peaks(&r);
    let amounts = r["amounts"].as_array().cloned().unwrap_or_default();
    let k = match (p["compound"].as_str(), p["peak"].as_u64()) {
        (Some(c), _) => {
            let a = amounts.iter().find(|a| a["compound"] == c).ok_or_else(|| format!("the method has no compound called \"{c}\". It has: {}", amounts.iter().filter_map(|a| a["compound"].as_str()).collect::<Vec<_>>().join(", ")))?;
            a["peak"].as_u64().ok_or_else(|| format!("{c} was not found in {}", r["sample"].as_str().unwrap_or("this run")))? as usize
        }
        (None, Some(k)) => k as usize,
        _ => return Err("which compound, or which peak?".into()),
    };
    let peak = list.get(k).ok_or_else(|| format!("there is no peak {k}. Peaks count from 0, and this run has {}", list.len()))?;
    let entry = amounts.iter().find(|a| a["peak"] == k).cloned().unwrap_or(Value::Null);
    let compound = entry["compound"].as_str();
    let height = case.method["calibration"]["height"] == true;
    let (of, value) = match entry["amount"].as_f64() { Some(a) => ("amount", a), None if height => ("height", peak.height), None => ("area", peak.area) };
    let t = Target { id: &id, compound, peak, home: &list, of, value };
    let again = [case.aside(e, &case.wider(WIDTHS[0]))?, case.aside(e, &case.wider(WIDTHS[1]))?];
    let rows = [row(&again[0], &id), row(&again[1], &id)];
    let word = word(&r, k, peak, &list, rows, &rows.map(peaks), height);
    let item = case.runs.iter().find(|r| r["id"] == id).cloned().unwrap_or_default();
    let signal = &run.signals[e.which(run.id, &item["signal"])?];
    let along = signal.axis.as_deref().unwrap_or("min");
    let sums = sums(&case, &now, &item, signal, peak, &entry);
    let mut warnings: Vec<String> = entry["flags"].as_array().map(|f| f.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or(peak.warnings.clone());
    warnings.extend(run.notes.iter().cloned());
    warnings.extend(r["notes"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from));
    let curve = compound.and_then(|c| now["curves"].as_array()?.iter().find(|q| q["compound"] == c));
    warnings.extend(curve.and_then(|c| c["notes"].as_array()).into_iter().flatten().filter_map(Value::as_str).map(String::from));
    let mut out = json!({
        "run": id, "sample": r["sample"], "role": r["role"], "file": run.file, "sha256": run.sha256, "signal": signal.name, "compound": compound, "peak": k, "retention_min": peak.retention_min,
        "of": of, "value": value, "unit": if of == "amount" { case.method["calibration"]["unit"].as_str().unwrap_or("").to_string() } else if of == "area" { if signal.axis.is_some() { format!("{}·{along}", signal.units) } else { format!("{}·s", signal.units) } } else { signal.units.clone() },
        "note": entry["note"], "steadiness": word, "steps": sums.0, "agrees": sums.1, "standards": standards(&now, curve, compound.and_then(|c| own_curve(&now, &id, c)).and_then(|o| o.around)), "warnings": warnings,
        "checks": r["checks"].as_array().into_iter().flatten().filter(|c| c["compound"].as_str() == compound && compound.is_some()).collect::<Vec<_>>(),
        "label": compound.and_then(|c| suspect(&case, &now, c)),
        "curve_moves": null,
        "limits_of_this": "Steady means that reasonable ways of measuring give the same number. It does not rule out a hidden peak, a bad injection or a wrong label, and it is not an error bar.",
    });
    if signal.axis.is_some() {
        out["measured_in"] = json!(along);
    }
    if p["moves"] != false {
        out["moves"] = moves(e, &case, &now, &t, along);
        out["curve_moves"] = json!(curve_moves(&out));
    }
    if p["points"] == true {
        let (a, b, line) = under(signal, peak);
        out["points"] = json!((a..=b).map(|i| [signal.time(i), signal.values[i], line(signal.time(i))]).collect::<Vec<_>>());
    }
    Ok(out)
}

/// The points under a peak and the level of its baseline at any time.
fn under<'a>(s: &Signal, p: &'a Peak) -> (usize, usize, impl Fn(f64) -> f64 + 'a) {
    let last = s.values.len().saturating_sub(1);
    let at = |t: f64| (((t - s.start_min) / s.step_min).round().max(0.0) as usize).min(last);
    let line = move |t: f64| {
        let ends = [[p.start_min, p.baseline[0]], [p.end_min, p.baseline[1]]];
        let c: &[[f64; 2]] = p.baseline_curve.as_deref().filter(|c| c.len() > 1).unwrap_or(&ends);
        let k = c.partition_point(|q| q[0] < t).clamp(1, c.len() - 1);
        c[k - 1][1] + (c[k][1] - c[k - 1][1]) * (t - c[k - 1][0]) / (c[k][0] - c[k - 1][0])
    };
    (at(p.start_min), at(p.end_min).max(at(p.start_min)), line)
}

/// The way from the trace to the number, one step at a time, and whether going it again on the
/// printed numbers arrives at the engine's own answer.
fn sums(case: &Case, now: &Value, item: &Value, s: &Signal, p: &Peak, entry: &Value) -> (Vec<Value>, bool) {
    let cal = &case.method["calibration"];
    let mut steps = vec![];
    let mut step = |title: &str, text: String, sum: Option<String>, value: Option<f64>| steps.push(json!({ "title": title, "text": text, "sum": sum, "value": value }));
    // Minutes are counted as seconds, a volume as it is.
    let (along, times, by) = match s.axis.as_deref() { None => ("min", "s", 60.0), Some(a) => (a, a, 1.0) };
    let units = if s.units.is_empty() { "units" } else { &s.units };
    let (a, b, line) = under(s, p);
    let net = |i: usize| s.values[i] - line(s.time(i));
    let mut sound = true;
    if p.kind == "Fit" {
        step("Area", format!("This peak shares the trace with a neighbour, so a curve was fitted to each. The area is the area under this peak's own curve, which is {} wide at half its height and stands on the baseline. It cannot be added up from the trace alone.", p.width_half_min.map_or("not measurably".into(), |w| format!("{} {along}", brief(w)))), Some(format!("area = {} {units}·{times}", full(p.area))), Some(p.area));
    } else {
        let count = b - a + 1;
        let sum: f64 = (a..=b).map(net).sum();
        let ends = (net(a) + net(b)) / 2.0;
        step("The points", format!("{count} points of {}, from {} to {} {along}, one every {} {along}.", s.name, said(s.time(a)), said(s.time(b)), full(s.step_min)), None, Some(count as f64));
        step("The baseline", match &p.baseline_curve {
            Some(c) if p.kind == "TT" => format!("It is the tail of the larger peak this one rides on, drawn on below it as the trace on both sides shows it: from {} at the start to {} {units} at the end, through {} points.", said(p.baseline[0]), said(p.baseline[1]), c.len()),
            Some(c) => format!("It follows a bend through {} points, from {} at the start to {} {units} at the end. Between them it is straight.", c.len(), said(p.baseline[0]), said(p.baseline[1])),
            None => format!("A straight line from {} {units} at the start to {} {units} at the end{}.", said(p.baseline[0]), said(p.baseline[1]), if p.manual { ", set by hand" } else { "" }),
        }, None, None);
        let area = printed(sum - ends) * printed(s.step_min) * by - printed(p.riders);
        let exact = close(area, p.area, 1e-6);
        // Between the points kept of a bend the line is straight, so there the sum can only come near.
        sound &= exact || p.baseline_curve.is_some() && close(area, p.area, 1e-2);
        step("Area", format!("Take the baseline from every point and add up what is left: {}. The first and the last point count half, so take off {}. Times the step{}.{}{}", said(sum), said(ends), if by == 1.0 { "" } else { ", times 60 seconds" }, if p.riders > 0.0 { format!(" Smaller peaks ride on its tail. They hold {}, and that goes off.", full(p.riders)) } else { String::new() }, if exact { String::new() } else { format!(" The program follows the bend at every point and gets {}. That is the number used from here.", full(p.area)) }), Some(format!("area = {} × {}{}{} = {} {units}·{times}", full(sum - ends), full(s.step_min), if by == 1.0 { "" } else { " × 60" }, if p.riders > 0.0 { format!(" − {}", full(p.riders)) } else { String::new() }, full(if exact { p.area } else { area }))), Some(p.area));
    }
    let height = cal["height"] == true;
    let mut y = if height { p.height } else { p.area };
    if height {
        step("Height", "The method uses height in place of area: the highest point above the baseline, placed by a parabola through the top three points.".into(), Some(format!("height = {} {units}", full(y))), Some(y));
    }
    let Some(compound) = entry["compound"].as_str() else { return (steps, sound) };
    let internal = cal["internal"].as_str();
    if internal == Some(compound) {
        step("Response", "This is the internal standard. The others are divided by it, and it gets no amount of its own.".into(), None, None);
        return (steps, sound);
    }
    if let Some(i) = internal {
        let r = row(now, &item["id"]);
        let k = r["amounts"].as_array().into_iter().flatten().find(|a| a["compound"] == i).and_then(|a| a["peak"].as_u64());
        let Some(q) = k.and_then(|k| peaks(r).into_iter().nth(k as usize)) else {
            step("Response", format!("The internal standard {i} was not found in this run, so there is no amount."), None, None);
            return (steps, sound);
        };
        if entry["note"] == "internal standard amount missing" {
            step("Response", format!("Other runs state how much of the internal standard {i} went in and this one does not. It cannot be guessed, so there is no amount."), None, None);
            return (steps, sound);
        }
        let (beside, added) = (if height { q.height } else { q.area }, item["amounts"][i].as_f64().filter(|a| *a > 0.0));
        let ratio = printed(y) / printed(beside) * added.unwrap_or(1.0);
        step("Response", format!("Divided by the {} of the internal standard {i} in the same run, times {}.", if height { "height" } else { "area" }, added.map_or("1, because no run states its amount".into(), |a| format!("the {} added of it", full(a)))), Some(format!("response = {} ÷ {} × {} = {}", full(y), full(beside), full(added.unwrap_or(1.0)), full(ratio))), Some(ratio));
        y = ratio;
    }
    let curve = now["curves"].as_array().into_iter().flatten().find(|c| c["compound"] == compound);
    let Some(own) = own_curve(now, &item["id"], compound) else {
        step("Calibration", format!("There is no curve for {compound}{}.", bracket(now, &item["id"], compound).or(curve).and_then(|c| c["problem"].as_str()).map(|p| format!(": {}", lower(p))).unwrap_or_default()), None, None);
        return (steps, sound);
    };
    let used = curve.and_then(|c| c["points"].as_array()).into_iter().flatten().filter(|q| q["skipped"] != true && q["zero"] != true && own.holds(&q["run"])).count();
    let f = &own.fit;
    let [c0, c1, c2] = f.coefficients.map(printed);
    let weight = cal["weight"].as_str().unwrap_or("1/x");
    let equation = format!("response = {}{}", if c0 != 0.0 { format!("{} {} × amount", paren(c0), signed(c1)) } else { format!("{} × amount", paren(c1)) }, if c2 != 0.0 { format!(" {} × amount²", signed(c2)) } else { String::new() });
    let which = if own.around.is_some() { format!("the {used} standards before and after this run") } else { format!("{used} standards") };
    let good = f.r2.map_or(String::new(), |r| format!(" R² {r:.6}."));
    if cal["curve"] == "one_point" {
        step("Calibration", format!("One level: the mean of response over amount, from {which}."), Some(equation), None);
    } else {
        step("Calibration curve", format!("{}, least squares through {which}, {}.{good}", match cal["curve"].as_str() { Some("linear_zero") => "A line through zero", Some("quadratic") => "A quadratic curve", _ => "A straight line" }, match weight { "none" => "not weighted".to_string(), w => format!("each weighted by {}", if w == "1/x2" { "1/x²" } else { w }) }), Some(equation), None);
    }
    let y = printed(y);
    let root = c1 * c1 - 4.0 * c2 * (c0 - y);
    let (sum, on_curve) = if c2 == 0.0 {
        (if c0 == 0.0 { format!("amount = {} ÷ {}", full(y), paren(c1)) } else { format!("amount = ({} − {}) ÷ {}", full(y), paren(c0), paren(c1)) }, (y - c0) / c1)
    } else if c1 > 0.0 {
        // The other form of the root takes one near number from another and loses digits.
        (format!("amount = 2 × ({} − {}) ÷ ({} + √({}² − 4 × {} × ({} − {})))", full(y), paren(c0), full(c1), full(c1), paren(c2), paren(c0), full(y)), 2.0 * (y - c0) / (c1 + root.sqrt()))
    } else {
        (format!("amount = (√({}² − 4 × {} × ({} − {})) − {}) ÷ (2 × {})", paren(c1), paren(c2), paren(c0), full(y), paren(c1), paren(c2)), (root.sqrt() - c1) / (2.0 * c2))
    };
    let Some(value) = entry["amount"].as_f64() else {
        step("Amount", format!("No amount on this curve gives a response of {}: {}.", full(y), entry["note"].as_str().unwrap_or("it lies outside it")), None, None);
        return (steps, sound);
    };
    step("Amount", if c2 == 0.0 { "The same equation, turned round.".into() } else { "The same equation, solved for the amount on its rising side.".into() }, Some(format!("{sum} = {}", full(on_curve))), Some(on_curve));
    let mut last = on_curve;
    let dilution = item["dilution"].as_f64().filter(|d| *d != 1.0);
    if let Some(d) = dilution.filter(|_| item["role"] != "standard") {
        last = printed(on_curve) * d;
        step("Dilution", format!("The sample was diluted {} times.", full(d)), Some(format!("amount = {} × {} = {}", full(on_curve), full(d), full(last))), Some(last));
    }
    sound &= close(last, value, 1e-5);
    if let (Some(sum), Some(v)) = (entry["prepared"]["sum"].as_str(), entry["prepared"]["content"].as_f64()) {
        let to = match entry["prepared"]["of"].as_str() { Some("unit") => "to what one unit holds", Some("weight") => "to a part of what was weighed", Some("flask") => "to what was in the flask", _ => "to the solution it came from" };
        step("Back to the sample", format!("With the weights and volumes of the preparation, the amount is worked back {to}."), Some(sum.into()), Some(v));
    }
    if !close(last, value, 1e-5) {
        step("This does not add up", format!("The steps above lead to {}, but the result is {}. Please report this.", full(last), full(value)), None, Some(value));
    }
    (steps, sound)
}

fn close(a: f64, b: f64, part: f64) -> bool {
    (a - b).abs() <= part * a.abs().max(b.abs())
}

/// The standards behind an amount, with what the curve makes of each.
fn standards(now: &Value, curve: Option<&Value>, around: Option<Vec<Value>>) -> Vec<Value> {
    curve.and_then(|c| c["points"].as_array()).into_iter().flatten().map(|q| {
        let why = if q["skipped"] == true { Some("left out by hand") } else if q["zero"] == true { Some("this calculation divides by the amount, which is 0") } else if around.as_ref().is_some_and(|a| !a.contains(&q["run"])) { Some("not next to this run") } else { None };
        json!({ "run": q["run"], "sample": name(now, &q["run"]), "amount": q["amount"], "response": q["response"], "back": q["back"], "error_percent": q["error_percent"], "used": why.is_none(), "why_not": why })
    }).collect()
}

// A wrong label ---------------------------------------------------------

/// What one curve says about its standards when some are left out or trade places.
struct Odd {
    runs: Vec<Value>,
    stated: Vec<f64>,
    implied: Vec<f64>,
    /// Largest error left among the standards that stay, in percent.
    left: f64,
    before: f64,
    swapped: bool,
}

/// Whether a standard lies further off than the others could miss it by. They foretell a standard
/// between them well and one beyond them badly, so an end of the curve needs more to stand out.
fn stands_out(rest: &[(f64, f64)], f: &Fit, curve: Curve, weight: Weight, q: (f64, f64)) -> bool {
    let Some(a) = f.amount(q.1) else { return false };
    let free = rest.len() as f64 - match curve { Curve::Linear => 2.0, Curve::LinearZero | Curve::OnePoint => 1.0, Curve::Quadratic => 3.0 };
    if free < 1.0 {
        return false;
    }
    // How far the others scatter around their own curve, as a part of each amount.
    let scatter = rest.iter().map(|p| f.amount(p.1).map_or(f64::INFINITY, |b| (b / p.0 - 1.0).powi(2))).sum::<f64>() / free;
    // What the same scatter in each of them does to the answer for this one.
    let carried: f64 = (0..rest.len()).map(|j| {
        let mut moved = rest.to_vec();
        moved[j].1 *= 1.0 + 1e-4;
        fit(&moved, curve, weight).ok().and_then(|g| g.amount(q.1)).map_or(f64::INFINITY, |b| ((b - a) / q.0 / 1e-4).powi(2))
    }).sum();
    // Student's t at 1%, for the number of standards to spare.
    let t = [63.7, 9.92, 5.84, 4.60, 4.03, 3.71, 3.50, 3.36, 3.25, 3.17][(free as usize - 1).min(9)];
    let own = (a / q.0).powi(2);
    (a / q.0 - 1.0).powi(2) > t * t * scatter * (own + carried)
}

/// Looks for the one standard, or the one amount, that the rest agree against. Answers only when
/// exactly one fits, and never when there are too few others to tell.
fn odd(now: &Value, compound: &str, curve: Curve, weight: Weight, limit: f64) -> Option<Odd> {
    let points: Vec<(Value, f64, f64)> = curve_of(now, compound)?["points"].as_array()?.iter().filter(|q| q["skipped"] != true && q["zero"] != true)
        .filter_map(|q| Some((q["run"].clone(), q["amount"].as_f64()?, q["response"].as_f64()?))).filter(|q| q.1 > 0.0).collect();
    let need = match curve { Curve::Linear => 5, Curve::LinearZero => 4, Curve::Quadratic => 6, Curve::OnePoint => return None };
    let levels = |p: &[(f64, f64)]| { let mut v: Vec<f64> = p.iter().map(|q| q.0).collect(); v.sort_by(f64::total_cmp); v.dedup(); v };
    let xy: Vec<(f64, f64)> = points.iter().map(|q| (q.1, q.2)).collect();
    let all = levels(&xy);
    // Every pair is tried, so a very long list would take too long to be worth it.
    if all.len() < need || points.len() > 60 {
        return None;
    }
    let worst = |f: &Fit, p: &[(f64, f64)]| p.iter().map(|q| f.amount(q.1).map_or(f64::INFINITY, |a| 100.0 * (a / q.0 - 1.0).abs())).fold(0.0, f64::max);
    let before = worst(&fit(&xy, curve, weight).ok()?, &xy);
    // The limit counts for the whole curve. Where the rest agree they agree far better than that.
    let agree = limit / 3.0;
    if before <= agree {
        return None;
    }
    let mut found: Vec<Odd> = vec![];
    let mut leave = |gone: &[usize]| {
        let rest: Vec<(f64, f64)> = (0..xy.len()).filter(|i| !gone.contains(i)).map(|i| xy[i]).collect();
        let Ok(f) = fit(&rest, curve, weight) else { return };
        let left = worst(&f, &rest);
        let implied: Option<Vec<f64>> = gone.iter().map(|&i| f.amount(xy[i].1)).collect();
        let Some(implied) = implied else { return };
        // Near a limit is no evidence. Its label has to be clearly off, and clearly more than the rest.
        let off = gone.iter().zip(&implied).map(|(&i, a)| 100.0 * (a / xy[i].0 - 1.0).abs()).fold(f64::MAX, f64::min);
        if left <= agree && off > limit && off > 5.0 * left && gone.iter().all(|&i| stands_out(&rest, &f, curve, weight, xy[i])) {
            found.push(Odd { runs: gone.iter().map(|&i| points[i].0.clone()).collect(), stated: gone.iter().map(|&i| xy[i].0).collect(), implied, left, before, swapped: false });
        }
    };
    (0..xy.len()).for_each(|i| leave(&[i]));
    for x in &all {
        let same: Vec<usize> = (0..xy.len()).filter(|&i| xy[i].0 == *x).collect();
        if same.len() > 1 { leave(&same) }
    }
    if found.is_empty() {
        for i in 0..xy.len() {
            for j in i + 1..xy.len() {
                if xy[i].0 == xy[j].0 { continue }
                let mut p = xy.clone();
                (p[i].0, p[j].0) = (xy[j].0, xy[i].0);
                let left = fit(&p, curve, weight).map_or(f64::INFINITY, |f| worst(&f, &p));
                if left <= agree {
                    found.push(Odd { runs: vec![points[i].0.clone(), points[j].0.clone()], stated: vec![xy[i].0, xy[j].0], implied: vec![xy[j].0, xy[i].0], left, before, swapped: true });
                }
            }
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

fn suspect(case: &Case, now: &Value, compound: &str) -> Option<Value> {
    let cal = &case.method["calibration"];
    let curve: Curve = serde_json::from_value(cal["curve"].clone()).unwrap_or_default();
    let weight: Weight = serde_json::from_value(cal["weight"].clone()).unwrap_or_default();
    let limit = case.method["limits"]["max_error_percent"].as_f64().filter(|l| *l > 0.0).unwrap_or(15.0);
    let o = odd(now, compound, curve, weight, limit)?;
    // The same tale from every compound points at the solution, not at a peak.
    let others: Vec<Odd> = now["curves"].as_array().into_iter().flatten().filter_map(|c| c["compound"].as_str()).filter(|c| *c != compound).filter_map(|c| odd(now, c, curve, weight, limit)).collect();
    let part = |o: &Odd| o.implied[0] / o.stated[0];
    let agree = others.iter().filter(|q| q.runs == o.runs && q.swapped == o.swapped && close(part(q), part(&o), 0.02)).count();
    let curves = now["curves"].as_array().into_iter().flatten().filter(|c| !c["fit"].is_null()).count();
    let unit = cal["unit"].as_str().filter(|u| !u.is_empty()).map(|u| format!(" {u}")).unwrap_or_default();
    let names = o.runs.iter().map(|r| name(now, r)).collect::<Vec<_>>().join(" and ");
    let implied = o.implied.iter().map(|v| brief(*v)).collect::<Vec<_>>().join(" and ");
    let first = if o.swapped {
        format!("The labels of {names} may be swapped. With their amounts exchanged, every standard comes within {}% of its stated amount. As they are, one is off by {}%.", two(o.left.max(0.01)), two(o.before))
    } else {
        format!("{names} may not hold what the label says. Without {}, every other standard comes within {}% of its stated amount. With {}, one is off by {}%. The others read {} as {implied}{unit}, where the label says {}{unit}.", if o.runs.len() > 1 { "them" } else { "it" }, two(o.left.max(0.01)), if o.runs.len() > 1 { "them" } else { "it" }, two(o.before), if o.runs.len() > 1 { "them" } else { "it" }, full(o.stated[0]))
    };
    let all = if agree > 0 { format!(" {} of {curves} compounds tell the same, which points to how the standard was made, injected or labelled, and not to one peak.", agree + 1) } else if curves > 1 { " Only this compound tells so, which points to its peak and not to the label.".into() } else { String::new() };
    Some(json!({
        "runs": o.runs, "samples": o.runs.iter().map(|r| name(now, r)).collect::<Vec<_>>(), "stated": o.stated, "implied": o.implied, "swapped": o.swapped, "error_before_percent": o.before, "error_left_percent": o.left, "compounds_that_agree": agree + 1,
        "text": format!("{first}{all} Check how it was prepared. Nothing has been changed or left out."),
    }))
}
