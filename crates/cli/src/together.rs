//! Many runs beside each other, for the terminal and for agents.
use crate::{brief::along, folder, schema::*, session::{in_its_unit, Session}};
use serde_json::{json, Value};

/// The whole study. Files in a folder that cannot be read are named, not passed over in silence.
fn study(s: &mut Session, o: &Value) -> Result<Value, String> {
    let mut runs = vec![];
    let mut skipped: Vec<String> = vec![];
    let texts = |k: &str| -> Vec<String> { o[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect() };
    if o["project_file"].is_string() {
        if !o["files"].is_null() || o["demo"] == true || !o["reference"].is_null() {
            return Err("use the project's own reference flags. Omit files, demo and reference".into());
        }
        let batch = crate::tools::comparison(s, o)?;
        let runs = batch["runs"].as_array().ok_or("project needs runs")?;
        let chosen: Vec<&Value> = runs.iter().filter(|r| r["reference"] == true).map(|r| &r["id"]).collect();
        let mut ask = json!({"method":{}, "runs":runs, "stretch":o["stretch"]});
        if !chosen.is_empty() { ask["reference"] = json!(chosen) }
        if batch["method"]["integration"].is_object() { ask["method"]["integration"] = batch["method"]["integration"].clone() }
        let mut v = s.engine.call("together", ask, &[])?;
        for (row, r) in v["runs"].as_array_mut().into_iter().flatten().zip(runs) { row["file"] = r["file"].clone() }
        v["not_read"] = json!([]);
        return Ok(v);
    }
    if o["demo"] == true {
        for f in s.engine.call("thirty", json!({}), &[])?.as_array().into_iter().flatten() {
            runs.push(s.engine.call("open", json!({ "name": f["name"] }), f["text"].as_str().unwrap_or("").as_bytes())?);
        }
    } else {
        if o["files"].is_null() { return Err("give files or project_file".into()) }
        let all = folder::expand(&texts("files"))?;
        for (n, f) in all.iter().enumerate() {
            s.step(n, all.len())?;
            // An archive or a result folder holds a sequence, so each injection is a run of its own.
            let list = s.inside(f).ok().flatten().map(|v| v["injections"].as_array().into_iter().flatten().filter(|i| i["note"].is_null()).map(|i| i["injection"].clone()).collect());
            for injection in list.unwrap_or_else(|| vec![Value::Null]) {
                s.injection = injection;
                match s.raw(f) {
                    Ok(r) => runs.push(r),
                    Err(e) => skipped.push(e),
                }
            }
        }
    }
    if runs.len() < 2 {
        return Err([vec!["comparing takes at least two runs that can be read".to_string()], skipped].concat().join(". "));
    }
    let wanted: Vec<String> = texts("reference").iter().map(|t| t.to_lowercase()).collect();
    let mut p = json!({
        "method": { "integration": { "from_min": o["from"], "to_min": o["to"] } },
        "runs": runs.iter().map(|r| json!({ "id": r["id"], "signal": o["signal"], "role": folder::part(r["sample"].as_str().unwrap_or(""), r["file"].as_str().unwrap_or(""), &r["hints"]["role"]).role })).collect::<Vec<_>>(),
        "stretch": o["stretch"] != false,
    });
    if !wanted.is_empty() {
        let holds = |v: &Value| v.as_str().is_some_and(|t| wanted.iter().any(|w| t.to_lowercase().contains(w)));
        let ids: Vec<&Value> = runs.iter().filter(|r| holds(&r["file"]) || holds(&r["sample"])).map(|r| &r["id"]).collect();
        if ids.is_empty() {
            return Err(format!("no run is called {}", wanted.join(" or ")));
        }
        p["reference"] = json!(ids);
    }
    let mut v = s.engine.call("together", p, &[])?;
    for (row, r) in v["runs"].as_array_mut().into_iter().flatten().zip(&runs) {
        row["file"] = r["file"].clone();
    }
    v["not_read"] = json!(skipped);
    Ok(v)
}

/// What matters in a few lines: the verdict, the runs to look at, drift, and how far to trust it.
fn brief(v: &Value) -> Value {
    // Adding zero turns a rounded -0 into 0.
    let round = |x: &Value, k: f64| x.as_f64().map(|x| (x * k).round() / k + 0.0);
    let rows = || v["runs"].as_array().into_iter().flatten();
    let differ: Vec<Value> = rows().filter(|r| r["notes"].as_array().is_some_and(|n| !n.is_empty())).map(|r| json!({
        "run": r["name"], "file": r["file"], "what": r["notes"].as_array().into_iter().flatten().map(|n| n["text"].clone()).collect::<Vec<_>>(),
        "late_min": round(&r["late_min"], 1e3), "size_percent": round(&r["size_percent"], 10.0), "cosine": round(&r["cosine"], 1e4),
    })).collect();
    let mut out = json!({
        "verdict": v["verdict"], "judged": v["judged"], "runs": rows().count(), "reference_runs": v["reference"].as_array().map_or(0, Vec::len),
        "reference": if v["reference_chosen"] == true { "chosen by you" } else { "all samples and checks, because none was chosen" },
        "differ": differ, "drift": v["drift"].as_array().into_iter().flatten().map(|d| d["text"].clone()).collect::<Vec<_>>(),
        "line_up_check": format!("The weakest match among runs that were lined up is {:.2}. Mirror images, which cannot really match, reach {:.2} at most.", v["check"]["weakest_match"].as_f64().unwrap_or(0.0), v["check"]["mirror_highest"].as_f64().unwrap_or(0.0)),
        "not_read": v["not_read"],
    });
    let count = |k: &str, one: &str| v[k].as_u64().filter(|n| *n > 0).map(|n| format!("{n} {one}{}", if n == 1 { "" } else { "s" }));
    let left: Vec<String> = count("blanks", "blank").into_iter().chain(count("standards", "standard")).collect();
    if !left.is_empty() {
        out["not_judged"] = json!(format!("{}, as their names or files say", left.join(" and ")));
    }
    if v["measured_in"].is_string() {
        out["measured_in"] = v["measured_in"].clone();
    }
    out
}

/// Peaks by runs: the area of each, empty where it was not found.
fn grid(v: &Value) -> Vec<Vec<Value>> {
    let peaks: Vec<&Value> = v["peaks"].as_array().into_iter().flatten().collect();
    let mut out = vec![[vec![json!("Run"), json!("File")], peaks.iter().map(|p| json!(format!("{:.2} {}", p["at_min"].as_f64().unwrap_or(0.0), along(v)))).collect()].concat()];
    for (i, r) in v["runs"].as_array().into_iter().flatten().enumerate() {
        out.push([vec![r["name"].clone(), r["file"].clone()], peaks.iter().map(|p| p["cells"][i]["area"].as_f64().map_or(Value::Null, |a| json!((a * 1e4).round() / 1e4))).collect()].concat());
    }
    out
}

pub fn csv(rows: &[Vec<Value>]) -> String {
    let cell = |v: &Value| match v {
        Value::Null => String::new(),
        Value::String(s) => {
            // A name that starts like a formula would run in a spreadsheet.
            let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.clone() };
            if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
        }
        v => v.to_string(),
    };
    rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(",") + "\n").collect()
}

/// `isocratic together`: what to print.
pub fn command(files: &[String], o: &Value, json_out: bool) -> Result<String, String> {
    let mut o = o.clone();
    (o["files"], o["stretch"]) = (json!(files), json!(o["no_stretch"] != true));
    if files.len() == 1 && crate::export::is_project(&files[0]) {
        o["project_file"] = json!(files[0]);
        o["allow_outside"] = json!(true);
        o["files"] = Value::Null;
    }
    let mut s = Session { time_unit: o["time_unit"].clone(), ..Session::default() };
    let mut v = study(&mut s, &o)?;
    if o["table"] == true && !json_out {
        return Ok(csv(&grid(&v)));
    }
    if json_out {
        if o["summary"] == true { v = brief(&v) }
        in_its_unit(&mut v);
        return Ok(format!("{v}\n"));
    }
    let b = brief(&v);
    let mut out = format!("{}\n", b["verdict"].as_str().unwrap_or(""));
    out += &format!("Reference: {} runs, {}\n", b["reference_runs"], b["reference"].as_str().unwrap_or(""));
    if let Some(t) = b["not_judged"].as_str() { out += &format!("Not judged: {t}\n") }
    for r in b["differ"].as_array().into_iter().flatten() {
        let what: Vec<&str> = r["what"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        out += &format!("\n  {}\n    {}\n", r["run"].as_str().unwrap_or(""), what.join("\n    "));
    }
    for d in b["drift"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        out += &format!("\n{d}\n");
    }
    out += &format!("\n{}\n", b["line_up_check"].as_str().unwrap_or(""));
    for f in b["not_read"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        out += &format!("Not read: {f}\n");
    }
    Ok(out)
}

/// What the agent tool `compare_runs` takes.
pub fn takes() -> Value {
    json!({
        "project_file": project_file(), "allow_outside": allow_outside(),
        "files": { "type": "array", "minItems": 1, "items": { "type": "string", "minLength": 1 }, "description": "Paths of the runs, or of a folder with runs, in the order they were injected" },
        "reference": { "type": "array", "items": { "type": "string", "minLength": 1 }, "description": "Runs that show what is usual: text that their file or sample name holds. All samples and checks when left out" },
        "signal": signal(), "time_unit": time_unit(), "from": number("Start, in the unit of the runs. Use it to skip the solvent front"), "to": number("End"),
        "stretch": yes("Allow an even stretch while lining up runs. Default true"),
        "table": { "type": "boolean", "description": "Also give the area of every peak in every run. null means not found, not zero" },
    })
}

pub fn compare_runs(s: &mut Session, a: &Value) -> Result<Value, String> {
    let v = study(s, a)?;
    let mut b = brief(&v);
    if a["table"] == true {
        b["table"] = json!(grid(&v));
    }
    Ok(b)
}
