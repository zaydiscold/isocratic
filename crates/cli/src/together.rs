//! Many runs beside each other, for the terminal and for agents.
use crate::session::Session;
use serde_json::{json, Value};
use std::{fs, path::Path};

pub const HELP: &str = "isocratic together <files or folder> [options]

Lines the runs up in time and says which of them differ from the rest, and where. Runs are taken in
the order of their names. Nothing is judged by fewer than five reference runs.

  --reference <text>     The runs that show what is usual: every run whose file or sample name holds
                         this text. Give it again for more. Without it, all samples and checks do
  --from <min>  --to <min>  Only this stretch of time. Use --from to skip the solvent front
  --signal <n or name>   Which detector signal, from 0
  --time-unit <word>     minutes or seconds, for text files that do not say
  --no-stretch           Only move runs, never stretch them evenly
  --table                Every peak in every run as CSV. An empty cell means not found, not zero
  --demo                 Use the built-in thirty made-up injections
  --json                 Everything, for programs";

/// The files a person or an agent named. A folder stands for the runs inside it.
fn files(from: &[String]) -> Result<Vec<String>, String> {
    let known = |p: &Path| p.extension().and_then(|x| x.to_str()).is_some_and(|x| ["cdf", "ch", "dx", "csv", "txt", "d"].contains(&x.to_ascii_lowercase().as_str()));
    let run = |p: &Path| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("d"));
    let mut out = vec![];
    for name in from {
        let path = Path::new(name);
        if path.is_dir() && !run(path) {
            let mut inside: Vec<_> = fs::read_dir(path).map_err(|e| format!("{name}: {e}"))?.flatten().map(|e| e.path()).filter(|p| known(p)).collect();
            inside.sort();
            if inside.is_empty() {
                return Err(format!("{name}: no run inside that this version can read"));
            }
            out.extend(inside.into_iter().map(|p| p.to_string_lossy().into_owned()));
        } else {
            out.push(name.clone());
        }
    }
    Ok(out)
}

/// The whole study. Files in a folder that cannot be read are named, not passed over in silence.
fn study(s: &mut Session, o: &Value) -> Result<Value, String> {
    let mut runs = vec![];
    let mut skipped: Vec<String> = vec![];
    let texts = |k: &str| -> Vec<String> { o[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect() };
    if o["demo"] == true {
        for f in s.engine.call("thirty", json!({}), &[])?.as_array().into_iter().flatten() {
            runs.push(s.engine.call("open", json!({ "name": f["name"] }), f["text"].as_str().unwrap_or("").as_bytes())?);
        }
    } else {
        for f in files(&texts("files"))? {
            match s.raw(&f) {
                Ok(r) => runs.push(r),
                Err(e) => skipped.push(e),
            }
        }
    }
    if runs.len() < 2 {
        return Err([vec!["comparing takes at least two runs that can be read".to_string()], skipped].concat().join(". "));
    }
    let wanted: Vec<String> = texts("reference").iter().map(|t| t.to_lowercase()).collect();
    let mut p = json!({
        "method": { "integration": { "from_min": o["from"], "to_min": o["to"] } },
        "runs": runs.iter().map(|r| json!({ "id": r["id"], "signal": o["signal"], "role": r["hints"]["role"] .as_str().filter(|r| ["standard", "check", "blank"].contains(r)).unwrap_or("unknown") })).collect::<Vec<_>>(),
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
    let round = |x: &Value, k: f64| x.as_f64().map(|x| (x * k).round() / k);
    let rows = || v["runs"].as_array().into_iter().flatten();
    let differ: Vec<Value> = rows().filter(|r| r["notes"].as_array().is_some_and(|n| !n.is_empty())).map(|r| json!({
        "run": r["name"], "file": r["file"], "what": r["notes"].as_array().into_iter().flatten().map(|n| n["text"].clone()).collect::<Vec<_>>(),
        "late_min": round(&r["late_min"], 1e3), "size_percent": round(&r["size_percent"], 10.0), "cosine": round(&r["cosine"], 1e4),
    })).collect();
    json!({
        "verdict": v["verdict"], "judged": v["judged"], "runs": rows().count(), "reference_runs": v["reference"].as_array().map_or(0, Vec::len),
        "reference": if v["reference_chosen"] == true { "chosen by you" } else { "all samples and checks, because none was chosen" },
        "differ": differ, "drift": v["drift"].as_array().into_iter().flatten().map(|d| d["text"].clone()).collect::<Vec<_>>(),
        "line_up_check": format!("The weakest match among runs that were lined up is {:.2}. Mirror images, which cannot really match, reach {:.2} at most.", v["check"]["weakest_match"].as_f64().unwrap_or(0.0), v["check"]["mirror_highest"].as_f64().unwrap_or(0.0)),
        "not_read": v["not_read"],
    })
}

/// Peaks by runs: the area of each, empty where it was not found.
fn grid(v: &Value) -> Vec<Vec<Value>> {
    let peaks: Vec<&Value> = v["peaks"].as_array().into_iter().flatten().collect();
    let mut out = vec![[vec![json!("Run"), json!("File")], peaks.iter().map(|p| json!(format!("{:.2} min", p["at_min"].as_f64().unwrap_or(0.0)))).collect()].concat()];
    for (i, r) in v["runs"].as_array().into_iter().flatten().enumerate() {
        out.push([vec![r["name"].clone(), r["file"].clone()], peaks.iter().map(|p| p["cells"][i]["area"].as_f64().map_or(Value::Null, |a| json!((a * 1e4).round() / 1e4))).collect()].concat());
    }
    out
}

fn csv(rows: &[Vec<Value>]) -> String {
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

/// `isocratic together ...`: what to print, or what went wrong and with which exit code.
pub fn command(args: &[String]) -> Result<String, (String, i32)> {
    let (mut o, mut list, mut refs) = (json!({ "stretch": true }), vec![], vec![]);
    let (mut json_out, mut table) = (false, false);
    let mut args = args.iter();
    while let Some(a) = args.next() {
        let mut next = || args.next().cloned().ok_or_else(|| (format!("{a} needs a value"), 2));
        match a.as_str() {
            "--json" => json_out = true,
            "--table" => table = true,
            "--demo" => o["demo"] = json!(true),
            "--no-stretch" => o["stretch"] = json!(false),
            "--reference" => refs.push(next()?),
            "--from" | "--to" => { let v = next()?; o[&a[2..]] = json!(v.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or((format!("{a} needs a number"), 2))?) }
            "--signal" => { let v = next()?; o["signal"] = v.parse::<u32>().map_or(json!(v), |n| json!(n)) }
            "--time-unit" => { let v = next()?; if v != "minutes" && v != "seconds" { return Err(("--time-unit is minutes or seconds".into(), 2)) } o["time_unit"] = json!(v) }
            _ if a.starts_with("--") => return Err((format!("there is no option {a}"), 2)),
            _ => list.push(a.clone()),
        }
    }
    if list.is_empty() && o["demo"] != true {
        return Ok(format!("{HELP}\n"));
    }
    (o["files"], o["reference"]) = (json!(list), json!(refs));
    let mut s = Session { time_unit: o["time_unit"].clone(), ..Session::default() };
    let v = study(&mut s, &o).map_err(|e| (e, 1))?;
    if table {
        return Ok(csv(&grid(&v)));
    }
    if json_out {
        return Ok(format!("{v}\n"));
    }
    let b = brief(&v);
    let mut out = format!("{}\n", b["verdict"].as_str().unwrap_or(""));
    out += &format!("Reference: {} runs, {}\n", b["reference_runs"], b["reference"].as_str().unwrap_or(""));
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

/// `isocratic together` from start to end.
pub fn run(args: &[String]) {
    use std::io::Write;
    match command(args) {
        Ok(text) => { let _ = std::io::stdout().lock().write_all(text.as_bytes()); }
        Err((e, code)) => {
            if args.iter().any(|a| a == "--json") && code == 1 { println!("{}", json!({ "error": e })) } else { eprintln!("isocratic: {e}{}", if code == 2 { ". Try isocratic together" } else { "" }) }
            std::process::exit(code)
        }
    }
}

/// The agent tool `compare_runs`.
pub fn tool() -> Value {
    json!({ "name": "compare_runs", "description": "Put many runs of one method side by side: line them up in time, match peaks without names, and say which runs differ from the rest and where. The answer is short. A run that agrees shows no difference, which does not prove it is the same sample. Nothing is judged by fewer than five reference runs.",
        "inputSchema": { "type": "object", "additionalProperties": false, "required": ["files"], "properties": {
            "files": { "type": "array", "items": { "type": "string" }, "description": "Paths of the runs, or of a folder with runs, in the order they were injected" },
            "reference": { "type": "array", "items": { "type": "string" }, "description": "Runs that show what is usual: text that their file or sample name holds. All samples and checks when left out" },
            "signal": { "type": ["integer", "string"], "description": "Which detector signal: its number, from 0, or its name. Default 0" },
            "time_unit": { "type": "string", "enum": ["minutes", "seconds"] },
            "from": { "type": "number", "description": "Start, in minutes. Use it to skip the solvent front" }, "to": { "type": "number", "description": "End, in minutes" },
            "table": { "type": "boolean", "description": "Also give the area of every peak in every run. null means not found, not zero" } } },
        "annotations": { "readOnlyHint": true, "destructiveHint": false, "openWorldHint": false } })
}

pub fn compare_runs(s: &mut Session, a: &Value) -> Result<Value, String> {
    if !a["files"].as_array().is_some_and(|f| f.iter().all(Value::is_string)) {
        return Err("\"files\" must be a list of paths".into());
    }
    let v = study(s, a)?;
    let mut b = brief(&v);
    if a["table"] == true {
        b["table"] = json!(grid(&v));
    }
    Ok(b)
}
