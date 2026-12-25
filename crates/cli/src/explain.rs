//! One result, taken apart: for a person at the terminal and for an agent.
use crate::{brief::{along, lean, sig}, export::is_project, schema::*, session::{in_its_unit, Session}, tools::sequence_of};
use serde_json::{json, Value};
use std::fmt::Write;

pub const ABOUT: &str = "Take one result apart: every step from the trace to the amount with its numbers, the standards behind it, how steady it is when measured in other reasonable ways, and what each other choice would give. Also says when a standard seems to be labelled wrongly, with the evidence. It changes nothing. Name a run and a compound, or a run and the time of a peak. Leave both out for one word on every result: steady, moves (a little) or hangs (on choices). That word is not an error bar and cannot see a hidden peak.";

/// What it takes besides a project.
pub fn takes() -> Value {
    json!({
        "file": file(), "signal": signal(), "time_unit": time_unit(), "injection": injection(),
        "run": { "type": ["string", "integer"], "description": "The run: its sample name, its file name, or its place in the sequence, from 1" },
        "compound": text("Name of the compound"),
        "at": number("Place of a peak without a name, in minutes, or in ml where the run counts in ml"),
    })
}

/// Answers the agent tool `explain_result`, in few enough words to read.
pub fn tool(s: &mut Session, a: &Value) -> Result<Value, String> {
    let v = answer(s, a)?;
    Ok(if v["runs"].is_array() { doubtful(&v) } else { short(v) })
}

/// One result without what is said twice, and with six digits.
fn short(mut v: Value) -> Value {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let table = |rows: Vec<Value>, columns: &[&str]| json!({ "columns": columns, "rows": rows.iter().map(|r| columns.iter().map(|k| sig(&r[*k])).collect::<Vec<_>>()).collect::<Vec<_>>() });
    let ways = list(&v["moves"]["ways"]);
    let cut: Vec<&Value> = ways.iter().filter(|w| w["counts"] == false).map(|w| &w["what"]).collect();
    if !cut.is_empty() { v["moves"]["not_in_the_range"] = json!({ "ways": cut, "because": "they cut real area away" }) }
    v["moves"]["ways"] = table(ways, &["what", "value", "change_percent"]);
    let standards = list(&v["standards"]);
    let left: Vec<String> = standards.iter().filter(|q| q["used"] == false).map(|q| format!("run {}: {}", q["run"], q["why_not"].as_str().unwrap_or("left out"))).collect();
    if !left.is_empty() { v["standards_left_out"] = json!(left) }
    v["standards"] = if standards.is_empty() { Value::Null } else { table(standards, &["run", "sample", "amount", "back", "error_percent", "response"]) };
    v["steps"] = list(&v["steps"]).iter().map(|s| format!("{}. {}{}", s["title"].as_str().unwrap_or(""), s["text"].as_str().unwrap_or(""), s["sum"].as_str().map_or(String::new(), |t| format!(" {t}")))).collect();
    // Said only when the steps do not lead to the number, which must never happen in silence.
    let v_agrees = v["agrees"] == true;
    if let Some(o) = v.as_object_mut() { if v_agrees { o.remove("agrees"); } ["sha256", "checks", "role"].iter().for_each(|k| { o.remove(*k); }) }
    // The range may be one of areas where the result is an amount. Then it has to say so.
    let same = v["steadiness"]["of"] == v["of"];
    if let Some(o) = v["steadiness"].as_object_mut() { o.remove("value"); if same { o.remove("of"); } }
    // Whatever is left with sixteen digits, the label included.
    fn six(v: &mut Value) {
        match v { Value::Array(a) => a.iter_mut().for_each(six), Value::Object(o) => o.values_mut().for_each(six), Value::Number(_) => *v = sig(v), _ => {} }
    }
    six(&mut v);
    lean(&mut v);
    v
}

/// One word for every result. The steady ones are counted, the others listed with the reason.
fn doubtful(v: &Value) -> Value {
    const MOST: usize = 150;
    let runs = || v["runs"].as_array().into_iter().flatten();
    // Runs in several units cannot share a column that is named after one.
    let mut units: Vec<&str> = runs().map(along).collect();
    units.dedup();
    let one = units.len() < 2;
    let (mut all, mut rows) = (0, vec![]);
    for r in runs() {
        for p in r["peaks"].as_array().into_iter().flatten() {
            all += 1;
            if p["steady"] == "steady" { continue }
            let at = if one { sig(&p["retention_min"]) } else { json!(format!("{} {}", sig(&p["retention_min"]), along(r))) };
            let value = if p["amount"].is_null() { &p["area"] } else { &p["amount"] };
            rows.push(json!([r["run"], r["sample"], p["compound"], at, sig(value), if p["amount"].is_null() { "area" } else { "amount" }, p["steady"], sig(&p["spread_percent"]), p["why"]]));
        }
    }
    let listed = rows.len();
    let failed = v["failed"].as_u64().filter(|n| *n > 0);
    rows.truncate(MOST);
    let mut o = json!({
        "steady": format!("{} of {all} results", all - listed), "measured_in": units.first().filter(|_| one),
        "columns": ["run", "sample", "compound", if one { "retention_min" } else { "at" }, "value", "of", "steady", "spread_percent", "why"], "rows": rows,
        "not_listed": (listed > MOST).then(|| format!("{} more that are not steady. isocratic explain lists them all", listed - MOST)),
        "failed_checks": failed.map(|n| format!("{n} check{} of this sequence failed. Steady does not speak about those. process_sequence lists them", if n == 1 { "" } else { "s" })),
        "next": "Name a run with a compound, or with at, for every step of one result",
    });
    if listed == 0 { o.as_object_mut().map(|o| o.remove("columns")); }
    lean(&mut o);
    o
}

fn answer(s: &mut Session, a: &Value) -> Result<Value, String> {
    let (p, home) = sequence_of(s, a)?;
    let batch = s.ready(&p, &home)?;
    about(s, batch, &a["run"], a["compound"].as_str(), a["at"].as_f64())
}

fn about(s: &mut Session, mut batch: Value, run: &Value, compound: Option<&str>, at: Option<f64>) -> Result<Value, String> {
    let out = s.engine.call("process", batch.clone(), &[])?;
    // Known from here on, so the widths are not measured again.
    (batch["peak_width_min"], batch["widening"]) = (out["peak_width_min"].clone(), out["widening"].clone());
    let runs = out["runs"].as_array().map_or(&[][..], Vec::as_slice);
    if run.is_null() && compound.is_none() && at.is_none() {
        let mut v = every(s, &batch, runs)?;
        v["failed"] = out["failed"].clone();
        return Ok(v);
    }
    let k = if run.is_null() && runs.len() == 1 { 0 } else { which(runs, run)? };
    batch["run"] = runs[k]["id"].clone();
    match (compound, at) {
        (Some(c), None) => {
            let known = runs[k]["amounts"].as_array().into_iter().flatten().filter_map(|a| a["compound"].as_str());
            batch["compound"] = json!(known.clone().find(|n| *n == c).or_else(|| known.clone().find(|n| n.eq_ignore_ascii_case(c))).unwrap_or(c));
        }
        (None, Some(t)) => {
            let near = |p: &Value| (p["retention_min"].as_f64().unwrap_or(f64::MAX) - t).abs();
            let peaks = runs[k]["peaks"].as_array().map_or(&[][..], Vec::as_slice);
            let best = (0..peaks.len()).filter(|&i| t >= peaks[i]["start_min"].as_f64().unwrap_or(f64::MAX) && t <= peaks[i]["end_min"].as_f64().unwrap_or(f64::MIN)).min_by(|&a, &b| near(&peaks[a]).total_cmp(&near(&peaks[b])));
            batch["peak"] = json!(best.ok_or_else(|| format!("no peak covers {t} in {}", runs[k]["sample"].as_str().unwrap_or("this run")))?);
        }
        _ => return Err("name a compound, or give the time of a peak".into()),
    }
    let mut v = s.engine.call("explain", batch, &[])?;
    // Outside the engine, runs and peaks count from 1.
    let place = |id: &Value| runs.iter().position(|r| r["id"] == *id).map(|k| k + 1);
    v["run"] = json!(k + 1);
    v["peak"] = json!(v["peak"].as_u64().map(|k| k + 1));
    v["standards"].as_array_mut().into_iter().flatten().for_each(|q| q["run"] = json!(place(&q["run"])));
    // Reaching in with brackets would turn "nothing wrong" into an entry with nothing in it.
    if let Some(list) = v.pointer_mut("/label/runs").and_then(Value::as_array_mut) {
        list.iter_mut().for_each(|r| *r = json!(place(r)));
    }
    Ok(v)
}

/// The run that is meant: by sample, by file, or by its place in the sequence.
fn which(runs: &[Value], run: &Value) -> Result<usize, String> {
    let want = match run { Value::String(t) => t.trim().to_string(), Value::Null => return Err("which run?".into()), v => v.to_string() };
    for key in ["sample", "file"] {
        let hits: Vec<usize> = (0..runs.len()).filter(|&i| runs[i][key].as_str().is_some_and(|n| n.trim().eq_ignore_ascii_case(&want))).collect();
        match hits[..] {
            [] => {}
            [k] => return Ok(k),
            _ => return Err(format!("{} runs are called \"{want}\": number {}. Give the number", hits.len(), hits.iter().map(|k| (k + 1).to_string()).collect::<Vec<_>>().join(", "))),
        }
    }
    match want.parse::<usize>() {
        Ok(k) if k >= 1 && k <= runs.len() => Ok(k - 1),
        _ => Err(format!("no run is called \"{want}\". There are: {}", runs.iter().take(40).filter_map(|r| r["sample"].as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// One word for every result, the doubtful ones first in each run.
fn every(s: &mut Session, batch: &Value, runs: &[Value]) -> Result<Value, String> {
    let said = s.engine.call("steady", batch.clone(), &[])?;
    let axes: Vec<Option<String>> = batch["runs"].as_array().into_iter().flatten().map(|r| s.engine.axis(r["id"].as_u64().unwrap_or(0) as u32, &r["signal"])).collect();
    let list: Vec<Value> = runs.iter().zip(said["runs"].as_array().into_iter().flatten()).zip(axes).enumerate().map(|(n, ((r, w), axis))| {
        let peaks: Vec<Value> = r["peaks"].as_array().into_iter().flatten().zip(w["peaks"].as_array().into_iter().flatten()).enumerate().map(|(k, (p, w))| {
            let a = r["amounts"].as_array().into_iter().flatten().find(|a| a["peak"] == k);
            json!({ "compound": a.map(|a| &a["compound"]), "retention_min": p["retention_min"], "amount": a.map(|a| &a["amount"]), "area": p["area"], "height": p["height"], "steady": w["steady"], "spread_percent": w["spread_percent"], "low": w["low"], "high": w["high"], "why": w["why"] })
        }).collect();
        let mut o = json!({ "run": n + 1, "sample": r["sample"], "role": r["role"], "peaks": peaks });
        if axis.is_some() {
            o["measured_in"] = json!(axis);
        }
        o
    }).collect();
    Ok(json!({ "runs": list }))
}

/// `isocratic explain <project or run> [--run name] [--compound name] [--at min]`
pub fn command(file: &str, o: &Value, as_json: bool) -> Result<String, String> {
    let mut a = o.clone();
    a[if is_project(file) { "project_file" } else { "file" }] = json!(file);
    // A person who types the name of a project trusts it.
    a["allow_outside"] = json!(true);
    let mut s = Session { time_unit: a["time_unit"].clone(), injection: a["injection"].clone(), ..Session::default() };
    a.as_object_mut().map(|o| o.remove("summary"));
    let mut v = if o["summary"] == true { tool(&mut s, &a)? } else { answer(&mut s, &a)? };
    if !as_json && v["steps"].is_array() { return Ok(written(&v)) }
    in_its_unit(&mut v);
    Ok(if as_json { format!("{v}\n") } else { everything(&v) })
}

/// Every result with its word. The reason stands below, once for all it holds for.
fn everything(v: &Value) -> String {
    let mut t = String::new();
    let (mut all, mut fine) = (0, 0);
    for r in v["runs"].as_array().into_iter().flatten() {
        let unit = along(r);
        let mut lines = String::new();
        for p in r["peaks"].as_array().into_iter().flatten() {
            all += 1;
            if p["steady"] == "steady" { fine += 1; continue }
            let at = ["retention_min", "retention_ml", "retention_cv", "retention_ul"].iter().find_map(|k| p[*k].as_f64()).unwrap_or(0.0);
            let (what, value) = if p["amount"].is_null() { ("area", &p["area"]) } else { ("amount", &p["amount"]) };
            let _ = writeln!(lines, "    {} at {at:.3} {unit}, {what} {}: {}", p["compound"].as_str().unwrap_or("Peak"), four(value), word(&p["steady"]).to_lowercase());
            if let Some(why) = p["why"].as_str() { let _ = writeln!(lines, "      {why}"); }
        }
        if !lines.is_empty() { let _ = writeln!(t, "  {}. {}\n{lines}", r["run"], r["sample"].as_str().unwrap_or("")); }
    }
    let failed = v["failed"].as_u64().filter(|n| *n > 0).map_or(String::new(), |n| format!("But {n} of the checks of this sequence failed. Steady does not speak about those: see isocratic process.\n"));
    format!("{fine} of {all} results are steady: reasonable ways of measuring give the same number.\n{failed}{}{t}Add --run and --compound, or --run and --at, to see every step of one result.\n", if fine < all { "\nThe others\n" } else { "" })
}

fn word(class: &Value) -> &'static str {
    match class.as_str() { Some("steady") => "Steady", Some("moves") => "Moves a little", _ => "Hangs on choices" }
}

/// A number with four digits.
fn four(v: &Value) -> String {
    match v.as_f64() {
        None => "none".into(),
        Some(v) if v == 0.0 => "0".into(),
        Some(v) if v.abs() < 1e-4 => format!("{v:.3e}"),
        Some(v) => format!("{v:.*}", (3 - v.abs().log10().floor() as i32).max(0) as usize),
    }
}

fn written(v: &Value) -> String {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let unit = text(&v["unit"]);
    let mut t = String::new();
    let _ = writeln!(t, "{} in {}: {} {unit}", v["compound"].as_str().map_or_else(|| format!("Peak at {:.3} {}", v["retention_min"].as_f64().unwrap_or(0.0), along(v)), String::from), text(&v["sample"]), four(&v["value"]));
    if let Some(n) = v["note"].as_str() { let _ = writeln!(t, "Note: {n}."); }
    let _ = writeln!(t, "\n{}. {}\n{}", word(&v["steadiness"]["steady"]), text(&v["steadiness"]["why"]), text(&v["limits_of_this"]));
    if let Some(c) = v["curve_moves"].as_str() { let _ = writeln!(t, "{c}"); }
    if let Some(l) = v["label"]["text"].as_str() { let _ = writeln!(t, "\nLook at this first\n  {l}"); }
    for w in v["warnings"].as_array().into_iter().flatten() { let _ = writeln!(t, "Warning: {}", text(w)); }
    let _ = writeln!(t, "\nHow it came about");
    for (i, s) in v["steps"].as_array().into_iter().flatten().enumerate() {
        let _ = writeln!(t, "  {}. {}. {}", i + 1, text(&s["title"]), text(&s["text"]));
        if let Some(sum) = s["sum"].as_str() { let _ = writeln!(t, "     {sum}"); }
    }
    if let Some(list) = v["standards"].as_array().filter(|l| !l.is_empty()) {
        let _ = writeln!(t, "\nThe standards behind it");
        for q in list {
            let _ = writeln!(t, "  {}{} stated {:>8}   found {:>8}   {:>8}{}", text(&q["sample"]), " ".repeat(28usize.saturating_sub(crate::session::cells(&text(&q["sample"])))), four(&q["amount"]), four(&q["back"]), q["error_percent"].as_f64().map_or(String::new(), |e| format!("{e:+.2}%")), q["why_not"].as_str().map_or(String::new(), |w| format!("   {w}")));
        }
    }
    let _ = writeln!(t, "\nWhat other choices give, from {} to {} {unit}", four(&v["moves"]["low"]), four(&v["moves"]["high"]));
    for w in v["moves"]["ways"].as_array().into_iter().flatten() {
        let _ = writeln!(t, "  {:<44} {:>10}  {:>9}{}", text(&w["what"]), if w["value"].is_null() { "not found".into() } else { four(&w["value"]) }, w["change_percent"].as_f64().map_or(String::new(), |c| format!("{c:+.2}%")), if w["counts"] == false { "   not in the range: it cuts real area away" } else { "" });
    }
    t
}
