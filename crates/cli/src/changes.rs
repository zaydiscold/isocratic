//! Hand edits and settings: making them, trying them, and saying plainly what each one did.
use crate::{brief::{along, amount_of, checks_of, grouped, sig, verdict}, schema};
use isocratic_core::engine::Engine;
use serde_json::{json, Value};

/// Where a setting of `changes` lives in a method.
fn place(setting: &str) -> &'static str {
    match setting {
        "fixed_windows" => "/",
        "curve" | "weight" | "height" => "calibration",
        _ => "integration",
    }
}

/// A change in words, with `UNIT` where the unit belongs, and the run it is about. Only the files say
/// whether a run counts in minutes, and they are read later.
pub struct Made(String, Option<usize>);
const UNIT: &str = "\u{0}";

/// The words for changes, once `result` tells what each run is measured in.
pub fn in_words(made: Vec<Made>, result: &Value) -> Vec<String> {
    made.into_iter().map(|Made(text, run)| text.replace(UNIT, along(run.map_or(result, |n| &result["runs"][n - 1])))).collect()
}

/// Makes changes to a project and says what each was, in words for the audit trail.
pub fn apply(p: &mut Value, wanted: &Value) -> Result<Vec<Made>, String> {
    schema::check(wanted, &schema::changes(), "changes")?;
    let names: Vec<String> = p["method"]["compounds"].as_array().into_iter().flatten().filter_map(|c| c["name"].as_str().map(String::from)).collect();
    let known = |i: usize, name: &str| names.iter().position(|n| n == name).ok_or_else(|| format!("changes[{i}] names \"{name}\", which is not in method.compounds.{} It has: {}", schema::meant(name, names.iter().map(String::as_str)), names.join(", ")));
    let mut said = vec![];
    for (i, c) in wanted.as_array().into_iter().flatten().enumerate() {
        let has = |k: &str| !c[k].is_null();
        let acts: Vec<&str> = ["edit", "clear_edit", "leave_out", "bring_back", "compound", "setting"].into_iter().filter(|k| has(k)).collect();
        let [act] = acts[..] else {
            return Err(format!("changes[{i}] must do one thing: edit, clear_edit, leave_out, bring_back, compound or setting. It has {}", if acts.is_empty() { "none of them".into() } else { acts.join(" and ") }));
        };
        let on_run = !matches!(act, "compound" | "setting");
        // A field that would do nothing is a slip, and says so.
        let idle = [("run", on_run), ("retention_min", act == "compound"), ("window_min", act == "compound"), ("value", act == "setting")].into_iter().find(|(k, fits)| has(k) && !fits);
        if let Some((k, _)) = idle {
            return Err(format!("changes[{i}]: \"{k}\" means nothing beside \"{act}\""));
        }
        if on_run {
            let count = p["runs"].as_array().map_or(0, Vec::len);
            let n = c["run"].as_f64().ok_or_else(|| format!("changes[{i}] needs \"run\""))? as usize;
            let r = p["runs"].get_mut(n - 1).ok_or_else(|| format!("changes[{i}]: there is no run {n}. The sequence has {count}"))?;
            let list = |r: &Value, k: &str| r[k].as_array().cloned().unwrap_or_default();
            let mut edits = list(r, "edits");
            let mut skip = list(r, "skip");
            match act {
                "edit" => {
                    let e = &c["edit"];
                    let span = || format!("{} to {} {UNIT}", sig(&e["start_min"]), sig(&e["end_min"]));
                    said.push(Made(match e["kind"].as_str() {
                        Some("set") => format!("Run {n}: baseline drawn from {}", span()),
                        Some("remove") => format!("Run {n}: peaks removed from {}", span()),
                        _ => format!("Run {n}: peak split at {} {UNIT}", sig(&e["at_min"])),
                    }, Some(n)));
                    edits.push(e.clone());
                }
                "clear_edit" => {
                    let k = c["clear_edit"].as_f64().unwrap_or(0.0) as usize;
                    if k > edits.len() {
                        return Err(format!("changes[{i}]: run {n} has {} hand edits, so there is no edit {k}", edits.len()));
                    }
                    edits.remove(k - 1);
                    said.push(Made(format!("Run {n}: hand edit {k} taken back"), None));
                }
                _ => {
                    let name = c[act].as_str().unwrap_or("");
                    known(i, name)?;
                    let (out, there) = (act == "leave_out", skip.iter().any(|s| s == name));
                    if out == there {
                        return Err(format!("changes[{i}]: {name} is {} its curve in run {n} already", if out { "left out of" } else { "on" }));
                    }
                    if out { skip.push(json!(name)) } else { skip.retain(|s| s != name) }
                    said.push(Made(format!("Run {n}: {name} {} its curve", if out { "left out of" } else { "put back on" }), None));
                }
            }
            (r["edits"], r["skip"]) = (json!(edits), json!(skip));
        } else if act == "compound" {
            let name = c["compound"].as_str().unwrap_or("");
            let k = known(i, name)?;
            if !has("retention_min") && !has("window_min") {
                return Err(format!("changes[{i}] needs \"retention_min\" or \"window_min\""));
            }
            for (field, word) in [("retention_min", "looked for at"), ("window_min", "window")] {
                if has(field) {
                    p["method"]["compounds"][k][field] = c[field].clone();
                    said.push(Made(format!("{name}: {word} {} {UNIT}", sig(&c[field])), None));
                }
            }
        } else {
            let name = c["setting"].as_str().unwrap_or("");
            if c.get("value").is_none() {
                return Err(format!("changes[{i}] needs \"value\". null makes {name} automatic"));
            }
            for part in ["method"].iter().chain(Some(&place(name)).filter(|x| **x != "/")) {
                let at = if *part == "method" { &mut p[*part] } else { &mut p["method"][*part] };
                if at.is_null() {
                    *at = json!({});
                }
            }
            let home = if place(name) == "/" { &mut p["method"] } else { &mut p["method"][place(name)] };
            if c["value"].is_null() {
                home.as_object_mut().map(|o| o.remove(name));
            } else {
                schema::check(&json!({ place(name): { name: c["value"] } })[place(name)], &if place(name) == "/" { schema::method() } else { schema::method()["properties"][place(name)].clone() }, &format!("changes[{i}].value"))
                    .map_err(|e| e.replace(&format!(".value.{name}"), ".value"))?;
                home[name] = c["value"].clone();
            }
            said.push(Made(format!("{name}: {}", if c["value"].is_null() { "automatic".into() } else { c["value"].to_string().replace('"', "") }), None));
        }
    }
    Ok(said)
}

// What an edit did ------------------------------------------------------

fn num(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}

/// The level of a peak's baseline at a time.
fn level(p: &Value, t: f64) -> f64 {
    let line: Vec<[f64; 2]> = match p["baseline_curve"].as_array().filter(|c| c.len() > 1) {
        Some(c) => c.iter().map(|q| [q[0].as_f64().unwrap_or(0.0), q[1].as_f64().unwrap_or(0.0)]).collect(),
        None => vec![[num(p, "start_min"), p["baseline"][0].as_f64().unwrap_or(0.0)], [num(p, "end_min"), p["baseline"][1].as_f64().unwrap_or(0.0)]],
    };
    let k = line.partition_point(|q| q[0] < t).clamp(1, line.len() - 1);
    let (a, b) = (line[k - 1], line[k]);
    if b[0] > a[0] { a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]) } else { a[1] }
}

/// A line for every hand edit: what it changed, the areas before and after, and a warning when the
/// line it drew runs through a peak. An edit that did nothing says so and why.
/// `items` carry the engine's own run numbers, `out` is the result with all edits in place.
pub fn what_edits_did(engine: &mut Engine, method: &Value, items: &[Value], out: &Value) -> Result<Vec<Value>, String> {
    let mut lines = vec![];
    // The widths measured for the whole sequence, so that one run by itself is searched the same way.
    let mut method = method.clone();
    if method["integration"].is_null() {
        method["integration"] = json!({});
    }
    for k in ["peak_width_min", "widening"] {
        method["integration"][k] = out[k].clone();
    }
    for (n, item) in items.iter().enumerate() {
        let edits = item["edits"].as_array().cloned().unwrap_or_default();
        if edits.is_empty() {
            continue;
        }
        let unit = along(&json!({ "measured_in": engine.axis(item["id"].as_u64().map_or(0, |i| i as u32), &item["signal"]) })).to_string();
        let mut peaks = |upto: usize| -> Result<Vec<Value>, String> {
            let mut v = engine.call("process", json!({ "method": method, "runs": [{ "id": item["id"], "signal": item["signal"], "edits": edits[..upto] }] }), &[])?;
            Ok(v["runs"][0]["peaks"].as_array_mut().map(std::mem::take).unwrap_or_default())
        };
        let automatic = peaks(0)?;
        let mut before = automatic.clone();
        for (k, e) in edits.iter().enumerate() {
            let after = peaks(k + 1)?;
            let same = |a: &Value, b: &Value| ["start_min", "retention_min", "end_min", "area"].iter().all(|f| a[*f] == b[*f]);
            let gone: Vec<&Value> = before.iter().filter(|a| !after.iter().any(|b| same(a, b))).collect();
            let new: Vec<&Value> = after.iter().filter(|a| !before.iter().any(|b| same(a, b))).collect();
            let times = |l: &[&Value]| l.iter().map(|p| format!("{:.3}", num(p, "retention_min"))).collect::<Vec<_>>().join(" and ");
            let total = |l: &[&Value]| l.iter().map(|p| num(p, "area")).sum::<f64>();
            let span = format!("between {} and {} {unit}", sig(&e["start_min"]), sig(&e["end_min"]));
            let did = match (e["kind"].as_str(), gone.is_empty(), new.is_empty()) {
                (Some("set"), true, true) if before.iter().any(|p| p["manual"] == true) => "nothing: the peak was measured there already".into(),
                (Some("set"), true, true) => format!("nothing: the run has too few points {span}"),
                (Some("set"), true, false) => format!("added a peak at {} {unit}", times(&new)),
                (Some("set"), false, _) => format!("measured the peak at {} {unit} again, on a baseline drawn by hand", times(&gone)),
                (Some("remove"), true, _) => format!("nothing: no peak has its top {span}"),
                (Some("remove"), false, _) => format!("removed the peak at {} {unit}", times(&gone)),
                (_, true, _) => format!("nothing: no peak lies at {} {unit}, or that is its very edge", sig(&e["at_min"])),
                (_, false, _) => format!("cut the peak at {} {unit} in two", times(&gone)),
            };
            let mut line = json!({ "run": n + 1, "edit": k + 1, "did": did });
            if !gone.is_empty() { line["area_before"] = json!(total(&gone)) }
            if !new.is_empty() { line["area_after"] = json!(total(&new)) }
            // A line that leaves the automatic baseline by much of the peak's height cuts through it.
            if e["kind"] == "set" {
                let mut remarks = vec![];
                for p in &new {
                    for (end, t, side) in [(0, num(p, "start_min"), "start"), (1, num(p, "end_min"), "end")] {
                        let Some(there) = automatic.iter().find(|q| t >= num(q, "start_min") && t <= num(q, "end_min")) else { continue };
                        let tall = automatic.iter().filter(|q| num(q, "retention_min") >= num(p, "start_min") && num(q, "retention_min") <= num(p, "end_min")).map(|q| num(q, "height")).fold(num(p, "height"), f64::max);
                        let off = p["baseline"][end].as_f64().unwrap_or(0.0) - level(there, t);
                        if off.abs() > 0.05 * tall {
                            remarks.push(format!("The {side} of this baseline lies {} {} the automatic one, {:.0}% of the height of the peak. The line probably runs through a peak, and the area is then wrong", sig(&json!(off.abs())), if off > 0.0 { "above" } else { "below" }, 100.0 * off.abs() / tall));
                        }
                    }
                }
                if !remarks.is_empty() { line["warnings"] = json!(remarks) }
            }
            lines.push(line);
            before = after;
        }
    }
    Ok(lines)
}

// Before and after ------------------------------------------------------

/// Only what differs between two results of the same sequence.
pub fn compare(before: &Value, after: &Value, wanted: &[String]) -> Value {
    let far = |a: &Value, b: &Value| match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() > 1e-9 * a.abs().max(b.abs()),
        _ => a != b,
    };
    let list = |v: &Value, k: &str| v[k].as_array().cloned().unwrap_or_default();
    let (mut amounts, mut peaks, mut checks, mut curves) = (vec![], vec![], vec![], vec![]);
    let (mut same_amounts, mut same_peaks) = (0, 0);
    for (a, b) in list(before, "runs").iter().zip(&list(after, "runs")) {
        let (n, pa, pb) = (&a["run"], list(a, "peaks"), list(b, "peaks"));
        let peak = |list: &[Value], x: &Value| x["peak"].as_u64().and_then(|k| list.get(k as usize).cloned()).unwrap_or(Value::Null);
        for (x, y) in list(a, "amounts").iter().zip(&list(b, "amounts")) {
            let (p, q) = (peak(&pa, x), peak(&pb, y));
            if !far(&x["amount"], &y["amount"]) && !far(&p["area"], &q["area"]) && x["note"] == y["note"] {
                same_amounts += 1;
                continue;
            }
            let percent = x["amount"].as_f64().zip(y["amount"].as_f64()).filter(|(a, _)| *a != 0.0).map(|(a, b)| (b / a - 1.0) * 100.0);
            amounts.push(json!([n, a["sample"], x["compound"], amount_of(x), amount_of(y), percent.map(|p| (p * 100.0).round() / 100.0), sig(&p["area"]), sig(&q["area"])]));
        }
        // Peaks without a name, told apart by where they start and end.
        let bare = |r: &Value, l: &[Value]| -> Vec<Value> { let named: Vec<u64> = list(r, "amounts").iter().filter_map(|x| x["peak"].as_u64()).collect(); l.iter().enumerate().filter(|(k, _)| !named.contains(&(*k as u64))).map(|(_, p)| p.clone()).collect() };
        let (ua, ub) = (bare(a, &pa), bare(b, &pb));
        let near = |p: &Value, l: &[Value]| {
            // The nearest one, not the first in reach: a wide peak can have a narrow neighbour within its width.
            let apart = |q: &Value| (num(p, "retention_min") - num(q, "retention_min")).abs();
            l.iter().filter(|q| apart(q) <= p["width_half_min"].as_f64().unwrap_or(0.02) / 2.0).min_by(|a, b| apart(a).total_cmp(&apart(b))).cloned()
        };
        for p in &ua {
            match near(p, &ub) {
                Some(q) if !far(&p["area"], &q["area"]) => same_peaks += 1,
                q => peaks.push(json!([n, sig(&p["retention_min"]), sig(&p["area"]), q.map_or(json!("gone"), |q| sig(&q["area"]))])),
            }
        }
        peaks.extend(ub.iter().filter(|q| near(q, &ua).is_none()).map(|q| json!([n, sig(&q["retention_min"]), "not there", sig(&q["area"])])));
        let (ca, cb) = (checks_of(a), checks_of(b));
        let find = |l: &[(String, String, Value)], x: &(String, String, Value)| l.iter().find(|y| y.0 == x.0 && y.1 == x.1).map(|y| y.2["pass"].clone());
        let word = |p: Option<Value>| match p { Some(Value::Bool(true)) => "passed", Some(_) => "failed", None => "not tested" };
        for x in ca.iter().chain(cb.iter().filter(|x| find(&ca, x).is_none())) {
            let (was, is) = (word(find(&ca, x)), word(find(&cb, x)));
            if was != is {
                checks.push(json!([n, x.0, x.1, was, is]));
            }
        }
    }
    for (a, b) in list(before, "curves").iter().zip(&list(after, "curves")) {
        let c = |v: &Value, i: usize| v["fit"]["coefficients"][i].clone();
        if (0..3).any(|i| far(&c(a, i), &c(b, i))) {
            let show = |v: &Value| if v["fit"].is_null() { json!(v["problem"]) } else { json!({ "c0": sig(&c(v, 0)), "c1": sig(&c(v, 1)), "c2": sig(&c(v, 2)), "r2": sig(&v["fit"]["r2"]) }) };
            curves.push(json!({ "compound": a["compound"], "before": show(a), "after": show(b) }));
        }
    }
    let (ma, mb) = (grouped(before), grouped(after));
    let only = |x: &[(String, Vec<String>)], y: &[(String, Vec<String>)]| -> Vec<Value> { x.iter().filter_map(|(t, at)| { let old = y.iter().find(|(u, _)| u == t).map_or(&[][..], |(_, l)| l); let at: Vec<&String> = at.iter().filter(|p| !old.contains(p)).collect(); (!at.is_empty()).then(|| json!({ "text": t, "at": at })) }).collect() };
    // Another curve moves every amount and no area. Then the areas say nothing.
    let mut heads = vec!["run", "sample", "compound", "before", "after", "change_percent", "area_before", "area_after"];
    if amounts.iter().all(|r: &Value| r[6] == r[7]) {
        heads.truncate(6);
        amounts.iter_mut().filter_map(Value::as_array_mut).for_each(|r| r.truncate(6));
    }
    let nothing = amounts.is_empty() && peaks.is_empty() && checks.is_empty() && curves.is_empty();
    let mut v = json!({
        "measured_in": crate::brief::along(after), "tried": wanted, "saved": false, "verdict_before": verdict(before), "verdict_after": verdict(after),
        "amount_unit": after["amount_unit"], "area_unit": crate::brief::area_unit(after),
        "amounts": { "columns": heads, "rows": amounts },
        "unnamed_peaks": { "columns": ["run", "retention_min", "area_before", "area_after"], "rows": peaks }, "checks": { "columns": ["run", "compound", "check", "before", "after"], "rows": checks },
        "curves": curves, "edits": after["edits"], "new_warnings": only(&mb, &ma), "warnings_gone": only(&ma, &mb),
        "same": format!("{same_amounts} amount{} and {same_peaks} unnamed peak{} stay as they were", if same_amounts == 1 { "" } else { "s" }, if same_peaks == 1 { "" } else { "s" }),
    });
    if nothing { v["nothing_changed"] = json!(true) }
    crate::brief::round_edits(&mut v);
    crate::brief::lean(&mut v);
    v
}
