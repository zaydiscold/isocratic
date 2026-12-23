//! `isocratic plan` and the agent tool `plan_gradient`: the next gradient from two or more runs.
use crate::{schema::{self, *}, session::Session};
use serde_json::{json, Value};
use std::path::Path;

pub const ABOUT: &str = "Plan a reversed-phase gradient from 2 or more runs of one mixture with different gradients (best: one about 3 times as long as the other, plus a third). Predicts when each compound leaves under any other gradient, and finds the shortest that keeps every pair apart. Leave compounds out and give files to get proposed matches back: check them, correct them, call again. A prediction is no result: tell the person to run it.";
pub const EXAMPLE: &str = r#"{
  "dead_min": 1.0,
  "dwell_min": 0.8,
  "goal": 1.5,
  "runs": [
    { "name": "fast", "file": "fast.cdf", "program": [[0, 5], [5, 95]] },
    { "name": "slow", "file": "slow.cdf", "program": [[0, 5], [15, 95]] }
  ],
  "try": [[0, 10], [8, 95]]
}
"#;
/// Peaks below this part of the whole area are not proposed as compounds.
const SMALL: f64 = 0.01;
const PROPOSED: &str = "Proposed from areas and order. Check them before relying on anything here";

pub fn takes() -> Value {
    let program = |about: &str| json!({ "type": "array", "minItems": 1, "maxItems": 50, "items": { "type": "array", "minItems": 2, "maxItems": 2, "items": { "type": "number" } }, "description": about });
    let pair = |about: &str| json!({ "type": "array", "minItems": 2, "maxItems": 2, "items": { "type": "number" }, "description": about });
    let times = |about: &str| json!({ "type": "array", "items": { "type": ["number", "null"] }, "description": about });
    let mut map = object(json!({ "minutes": pair("Shortest and longest gradient"), "start": pair("Lowest and highest start, in percent"), "end": number("Percent at the end") }), &[]);
    map["description"] = json!("Which gradients to compare. What is left out follows from the runs");
    json!({
        "dead_min": above_zero("When something that is not held comes out"),
        "dwell_min": { "type": "number", "minimum": 0, "description": "Dwell volume divided by flow. Ask the person, never guess it: a wrong one shifts every prediction" },
        "goal": above_zero("Resolution every pair should have. Default 1.5"),
        "runs": { "type": "array", "minItems": 2, "maxItems": 20, "description": "Runs of the same mixture, each with another gradient", "items": object(json!({ "name": text("Name of the run"), "file": schema::file(), "signal": signal(), "injection": injection(), "program": program("[minutes, percent of strong solvent] pairs as set at the pump") }), &["program"]) },
        "compounds": { "type": "array", "minItems": 2, "maxItems": 200, "description": "Which peak is which. Leave out to have it proposed from the files", "items": object(json!({ "name": { "type": "string", "minLength": 1 }, "at_min": times("Retention in each run, in their order. null where not seen"), "width_half_min": times("Width at half height in each run") }), &["name", "at_min"]) },
        "try": program("A gradient to look at closely"),
        "map": map,
    })
}

/// Everything the engine says, and the plan as it was worked out, with proposed matches in it.
fn work(s: &mut Session, a: &Value, home: &Path) -> Result<Value, String> {
    let empty = vec![];
    let runs = a["runs"].as_array().unwrap_or(&empty);
    let name = |i: usize, r: &Value| r["name"].as_str().or(r["file"].as_str()).map_or(format!("run {}", i + 1), String::from);
    let mut plan = json!({ "dead_min": a["dead_min"], "dwell_min": a["dwell_min"], "runs": runs.iter().enumerate().map(|(i, r)| json!({ "name": name(i, r), "program": r["program"] })).collect::<Vec<_>>(), "compounds": a["compounds"] });
    for k in ["goal", "try"] {
        if !a[k].is_null() { plan[k] = a[k].clone() }
    }
    let mut unsure = json!([]);
    let proposed = a["compounds"].is_null();
    if proposed {
        (plan["compounds"], unsure) = propose(s, a, runs, home)?;
    }
    let map = if a["map"].is_null() { json!({}) } else { a["map"].clone() };
    let mut v = s.engine.call("plan", json!({ "plan": plan, "map": map }), &[])?;
    if proposed {
        v["matches"] = json!(PROPOSED);
        v["unsure_matches"] = unsure;
    }
    v["plan"] = plan;
    Ok(v)
}

fn propose(s: &mut Session, a: &Value, runs: &[Value], home: &Path) -> Result<(Value, Value), String> {
    let dead = a["dead_min"].as_f64().ok_or("dead_min is missing")?;
    let mut lists: Vec<Vec<Value>> = vec![];
    for r in runs {
        let f = r["file"].as_str().ok_or("give compounds, or a file for every run so that they can be proposed")?;
        s.injection = r["injection"].clone();
        let v = s.peaks(&home.join(f).to_string_lossy(), &json!({ "signal": r["signal"] }))?;
        if v["measured_in"].is_string() {
            return Err(format!("{f} is measured in {}, and a gradient is planned in minutes", v["measured_in"].as_str().unwrap_or_default()));
        }
        lists.push(v["peaks"].as_array().cloned().unwrap_or_default());
    }
    s.injection = Value::Null;
    matched(s, dead, lists)
}

/// Compounds out of the peaks of every run, and the names of those that are doubtful.
fn matched(s: &mut Session, dead: f64, peaks: Vec<Vec<Value>>) -> Result<(Value, Value), String> {
    let mut lists: Vec<Vec<Value>> = vec![];
    for run in peaks {
        let held: Vec<Value> = run.into_iter().filter(|p| p["retention_min"].as_f64().is_some_and(|t| t > dead * 1.05) && p["area"].as_f64().is_some_and(|x| x > 0.0)).collect();
        let all: f64 = held.iter().filter_map(|p| p["area"].as_f64()).sum();
        lists.push(held.into_iter().filter(|p| p["area"].as_f64().is_some_and(|x| x >= SMALL * all)).collect());
    }
    let spots: Vec<Vec<Value>> = lists.iter().map(|l| l.iter().map(|p| json!({ "at_min": p["retention_min"], "area": p["area"] })).collect()).collect();
    let v = s.engine.call("plan_match", json!({ "runs": spots }), &[])?;
    let mut unsure = vec![];
    let compounds: Vec<Value> = v["rows"].as_array().into_iter().flatten().enumerate().map(|(i, row)| {
        let name = format!("Peak {}", i + 1);
        if row["unsure"] == true { unsure.push(name.clone()) }
        let of = |k: &str| row["peaks"].as_array().into_iter().flatten().enumerate().map(|(r, p)| p.as_u64().map_or(Value::Null, |p| lists[r][p as usize][k].clone())).collect::<Vec<_>>();
        json!({ "name": name, "at_min": of("retention_min"), "width_half_min": of("width_half_min") })
    }).collect();
    Ok((json!(compounds), json!(unsure)))
}

fn words_for(program: &Value) -> String {
    program.as_array().into_iter().flatten().map(|p| format!("{}% at {} min", (p[1].as_f64().unwrap_or(0.0) * 10.0).round() / 10.0, (p[0].as_f64().unwrap_or(0.0) * 100.0).round() / 100.0)).collect::<Vec<_>>().join(", ")
}

/// The map in a few words. In full it is hundreds of cells.
fn brief(v: &Value) -> Value {
    let round = |x: &Value, k: f64| x.as_f64().map(|x| (x * k).round() / k);
    let cond = |c: &Value| if c.is_null() { Value::Null } else { json!({ "program": c["program"].as_array().into_iter().flatten().map(|p| [round(&p[0], 100.0), round(&p[1], 10.0)]).collect::<Vec<_>>(), "gradient": words_for(&c["program"]), "resolution": round(&c["resolution"], 100.0), "hardest_pair": format!("{} and {}", c["pair"][0].as_str().unwrap_or(""), c["pair"][1].as_str().unwrap_or("")), "last_peak_min": round(&c["last_min"], 100.0) }) };
    let words = || v["map"]["words"].as_array().into_iter().flatten();
    let (safe, all) = (words().filter(|w| *w == "safe").count(), words().count());
    let mut out = json!({
        "verdict": if safe > 0 { format!("{safe} of {all} gradients tried keep every pair apart in both models, with room for small slips. A prediction, not a result: run it to confirm") } else if v["doubtful"] == true { "Nothing is called safe, because the times of some compounds do not fit. Check the matches first".into() } else { format!("None of the {all} gradients tried keeps every pair apart in both models. Another solvent, pH, temperature or column may") },
        "fastest": cond(&v["map"]["fastest"]), "roomiest": cond(&v["map"]["roomiest"]), "run_that_teaches_most": cond(&v["map"]["teaches_most"]),
        "compounds": v["compounds"].as_array().into_iter().flatten().zip(v["plan"]["compounds"].as_array().into_iter().flatten()).map(|(c, p)| { let mut c = c.clone(); c["at_min"] = p["at_min"].clone(); c["off_percent"] = json!(round(&c["off_percent"], 100.0)); for k in ["ln_k_at_35", "steepness"] { c[k] = json!(round(&c[k], 100.0)) } if let Some(o) = c.as_object_mut() { o.retain(|k, v| !v.is_null() && k != "runs" && !v.as_array().is_some_and(|a| k == "notes" && a.is_empty())) } c }).collect::<Vec<_>>(),
        "notes": v["notes"],
    });
    if !v["try"].is_null() {
        out["try"] = cond(&v["try"]);
        out["try"]["inside_what_was_run"] = v["try"]["inside"].clone();
        out["try"]["peaks"] = v["try"]["peaks"].as_array().into_iter().flatten().map(|p| json!({ "name": p["name"], "at_min": round(&p["at_min"], 1e3), "other_model_min": round(&p["other_model_min"], 1e3) })).collect();
    }
    for k in ["matches", "unsure_matches"] {
        if !v[k].is_null() { out[k] = v[k].clone() }
    }
    out
}

pub fn tool(s: &mut Session, a: &Value) -> Result<Value, String> {
    work(s, a, Path::new("")).map(|v| brief(&v))
}

/// The built-in made-up mixture, worked through like files on a disk.
fn demo(s: &mut Session) -> Result<Value, String> {
    let d = s.engine.call("plan_demo", json!({}), &[])?;
    let mut lists = vec![];
    for r in d["runs"].as_array().into_iter().flatten() {
        let run = s.engine.call("open", json!({ "name": r["name"] }), r["text"].as_str().unwrap_or("").as_bytes())?;
        let v = s.engine.call("process", json!({ "method": {}, "runs": [{ "id": run["id"] }] }), &[])?;
        lists.push(v["runs"][0]["peaks"].as_array().cloned().unwrap_or_default());
    }
    let (compounds, unsure) = matched(s, d["dead_min"].as_f64().unwrap_or(0.0), lists)?;
    let plan = json!({ "dead_min": d["dead_min"], "dwell_min": d["dwell_min"], "runs": d["runs"].as_array().into_iter().flatten().map(|r| json!({ "name": r["name"], "program": r["program"] })).collect::<Vec<_>>(), "compounds": compounds });
    let mut v = s.engine.call("plan", json!({ "plan": plan, "map": {} }), &[])?;
    (v["matches"], v["unsure_matches"], v["plan"]) = (json!(PROPOSED), unsure, plan);
    Ok(v)
}

/// `isocratic plan <plan.json>`. File names in it start from its own folder.
pub fn file(s: &mut Session, f: &str, full: bool) -> Result<Value, String> {
    if f == "demo" {
        return demo(s).map(|v| if full { v } else { brief(&v) });
    }
    let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
    let a: Value = serde_json::from_str(&text).map_err(|e| format!("{f}: {e}"))?;
    check(&a, &object(takes(), &["dead_min", "dwell_min", "runs"]), f)?;
    let v = work(s, &a, Path::new(f).parent().unwrap_or(Path::new("")))?;
    Ok(if full { v } else { brief(&v) })
}
