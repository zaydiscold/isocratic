//! A Model Context Protocol server: one JSON message per line, in and out.
use crate::{export, session::Session};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::Path;

const PROJECT: &str = "The sequence: {method, runs}. \
method: {compounds: [{name, retention_min, window_min}], \
calibration: {curve: linear|linear_zero|quadratic|one_point, weight: none|1/x|1/x2, unit, height: true to use height in place of area, internal: name of the compound used as internal standard (state its amount in every run or in none), bracketing: none|overall|each (each takes out drift between the standards before and after a sample)}, \
integration: {peak_width_min, widening, slope, min_height, from_min, to_min, overlap: auto|drop|fit}, void_min, \
fixed_windows: true to keep the time windows in place in a run that came early or late (by default they move along when several compounds agree, and a note says so), \
limits: {min_resolution, min_tailing, max_tailing, min_plates, min_signal_to_noise, min_r2, max_error_percent, max_rsd_percent, max_drift_percent, internal_range_percent: [low, high], max_blank_percent}, \
related: {main, against: total|main|reference, reference: {sample, percent}, threshold_percent, limit_percent, limit_total_percent, ignore_before_min, round_first} for impurities, where a compound may also have relative_response and limit_percent, \
uniformity: {compound} for content uniformity}. \
Leave integration out unless the result looks wrong: widths are then measured from the standards. \
runs: [{file, sample: a name to use in place of the one in the file, time_unit: minutes|seconds for a text file that does not say, signal: number or name, role: standard|check|unknown|blank, amount: what a standard or check holds of every compound, amounts: {compound: amount} where they differ, dilution (taken from the file when it states one and this is left out), \
prep: {weight, purity_percent, volumes: [flask, [taken, made up to]], unit_weight, label_claim, label_claims: {compound: n}, recovery_percent} instead of an amount for a weighed standard, or for the content of a weighed sample, \
edits: [{kind: set, start_min, end_min} | {kind: split, at_min} | {kind: remove, start_min, end_min}], skip: [compounds to leave out of the curve]}]";

fn tools() -> Value {
    let file = json!({ "type": "string", "description": "Path to a .cdf, .ch, .dx, .csv or .txt file, or a ChemStation .D folder" });
    let tool = |name: &str, about: &str, props: Value, need: &[&str]| json!({ "name": name, "description": about, "inputSchema": { "type": "object", "properties": props, "required": need, "additionalProperties": false }, "annotations": { "readOnlyHint": !["save_project", "export_file"].contains(&name), "destructiveHint": false, "openWorldHint": false } });
    let num = |d: &str| json!({ "type": "number", "description": d });
    let signal = json!({ "type": ["integer", "string"], "description": "Which detector signal: its number, from 0, or its name. Default 0" });
    let unit = json!({ "type": "string", "enum": ["minutes", "seconds"], "description": "Settles what the times in a text file mean, when a note says that the file does not tell" });
    let folder = json!({ "type": "string", "description": "Folder the project's file names are relative to" });
    let project = json!({ "type": "object", "description": PROJECT });
    let peaks = json!({ "file": file, "signal": signal, "time_unit": unit, "from": num("Ignore peaks before this time, in minutes. Use it to skip the solvent front"), "to": num("Ignore peaks after this time, in minutes"), "width": num("Width at half height of the narrowest peak, in minutes. Measured from the run when left out, which is best"), "widening": num("How much wider peaks get with every minute, 0 in a gradient. Measured when left out"), "min_height": num("Smallest height to keep. Set from the noise when left out"), "slope": num("Slope that starts a peak, in signal units per minute. Set from the noise when left out"), "void": num("Void time in minutes, for retention factors"), "overlap": json!({ "type": "string", "enum": ["auto", "drop", "fit"], "description": "Merged peaks: auto (default) fits a curve to each where a cut would misplace area and cuts elsewhere, drop always cuts at the valley as most software does, fit fits wherever the curves describe the trace" }) });
    json!([
        tool("read_run", "Say what a chromatography file holds: sample, method, detector signals, time range, SHA-256 fingerprint and anything that had to be assumed. Start here with an unknown file.", json!({ "file": file, "time_unit": unit }), &["file"]),
        tool("find_peaks", "Find and integrate the peaks in one run. Returns retention time, height, area, USP plates, tailing, resolution, signal to noise and warnings for each peak. Read the warnings before trusting an area.", peaks.clone(), &["file"]),
        tool("read_trace", "The trace itself as [minutes, signal] pairs, thinned out so that no peak vanishes. Use it to look at a doubtful stretch.", json!({ "file": file, "signal": signal, "time_unit": unit, "from": num("Start, in minutes"), "to": num("End, in minutes"), "points": num("About how many points to return, 10 to 5000. Default 400") }), &["file"]),
        tool("process_sequence", "Process a whole sequence in one step: integrate every run, build a calibration curve per compound, work out amounts in unknowns, compare repeats and test system suitability. Give either a saved project file or the project itself. Report each amount with its note and flags, and each sample with its verdict and reasons.", json!({ "project_file": { "type": "string", "description": "Path to a saved Isocratic project" }, "project": project, "folder": folder }), &[]),
        tool("save_project", "Write a sequence to a new .isocratic file with every source file inside it and an audit trail, for a person to open, check and correct in the Isocratic app. Never replaces a file.", json!({ "project": project, "folder": folder, "save_as": { "type": "string", "description": "Path of the new file, ending in .isocratic" }, "prepared_by": { "type": "string", "description": "Who prepared it, for the audit trail" } }), &["project", "save_as"]),
        tool("export_file", "Write results for other programs. The ending of save_as says what it becomes: .xlsx (a workbook with live formulas), .csv (one row per run and compound) or .cdf (AIA/ANDI for chromatography software, one numbered file per run). Give a data file, a saved project file or the project itself. Never replaces a file.", json!({ "file": file, "project_file": { "type": "string", "description": "Path to a saved Isocratic project" }, "project": project, "folder": folder, "signal": signal, "time_unit": unit, "save_as": { "type": "string", "description": "Path of the new file, ending in .xlsx, .csv or .cdf" } }), &["save_as"]),
        tool("compare_with_instrument", "Put our peaks beside the peak table the instrument software saved, for every detector signal that has one. on_their_baseline_percent is the difference when we measure on the baseline their software drew: near zero means the arithmetic agrees and any other difference is where the baseline goes.", peaks, &["file"]),
        tool("verify_project", "Check that nobody changed a saved project outside Isocratic: the audit trail, method, amounts and hand edits, and every source file against its fingerprint. Problems found when it was opened before are listed in earlier_problems.", json!({ "project_file": { "type": "string" } }), &["project_file"]),
        tool("run_demo", "Process the built-in synthetic coffee and tea sequence. Useful for learning the output shape. The numbers are invented.", json!({}), &[])
    ])
}

/// Refuses a call that leaves out what a tool needs, or names something it does not know. A slip in
/// an option's name would otherwise change nothing without a word.
fn fits(name: &str, a: &Value) -> Result<(), String> {
    let all = tools();
    let tool = all.as_array().into_iter().flatten().find(|t| t["name"] == name).ok_or_else(|| format!("no tool called {name}"))?;
    let (props, need) = (&tool["inputSchema"]["properties"], &tool["inputSchema"]["required"]);
    if let Some(k) = a.as_object().and_then(|o| o.keys().find(|k| props.get(k.as_str()).is_none())) {
        let known: Vec<&str> = props.as_object().map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
        return Err(format!("{name} has no option \"{k}\". It takes: {}", known.join(", ")));
    }
    match need.as_array().into_iter().flatten().filter_map(Value::as_str).find(|k| a[*k].is_null()) {
        Some(k) => Err(format!("{name} needs \"{k}\"")),
        None => Ok(()),
    }
}

fn call(s: &mut Session, name: &str, a: &Value) -> Result<Value, String> {
    fits(name, a)?;
    let text = |k: &str| a[k].as_str().ok_or_else(|| format!("\"{k}\" must be text"));
    let folder = Path::new(a["folder"].as_str().unwrap_or("."));
    s.time_unit = a["time_unit"].clone();
    match name {
        "read_run" => s.open(text("file")?),
        "find_peaks" => s.peaks(text("file")?, a),
        "read_trace" => s.sketch(text("file")?, a),
        "process_sequence" if a["project_file"].is_string() => s.process_file(text("project_file")?),
        "process_sequence" if a["project"].is_object() => s.process(&a["project"], folder),
        "process_sequence" => Err("give project_file or project".into()),
        "save_project" => s.save(&a["project"], folder, text("save_as")?, a["prepared_by"].as_str().unwrap_or("agent")),
        "export_file" if a["project"].is_object() => export::project(s, &a["project"], folder, text("save_as")?),
        "export_file" => export::file(s, a["project_file"].as_str().or(a["file"].as_str()).ok_or("give file, project_file or project")?, text("save_as")?, &json!({ "signal": a["signal"] })),
        "compare_with_instrument" => s.compare(text("file")?, a),
        "verify_project" => s.verify_file(text("project_file")?),
        "run_demo" => s.demo(),
        _ => Err(format!("no tool called {name}")),
    }
}

pub fn answer(s: &mut Session, m: &Value) -> Option<Value> {
    let id = m.get("id").filter(|i| !i.is_null())?;
    let ok = |r: Value| json!({ "jsonrpc": "2.0", "id": id, "result": r });
    Some(match m["method"].as_str().unwrap_or("") {
        "initialize" => ok(json!({ "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": { "tools": {} }, "serverInfo": { "name": "isocratic", "version": isocratic_core::VERSION }, "instructions": "Reads and processes chromatography files. Nothing here changes a source file. Times are minutes, areas are signal units times seconds. Leave settings out unless a result looks wrong: they are measured from the data. Always pass on warnings, notes and flags with the numbers they belong to." })),
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({ "tools": tools() })),
        "tools/call" => {
            let p = &m["params"];
            // Each call starts clean, so results never depend on earlier calls.
            *s = Session::default();
            match call(s, p["name"].as_str().unwrap_or(""), &p["arguments"]) {
                Ok(v) => ok(json!({ "content": [{ "type": "text", "text": v.to_string() }], "structuredContent": v })),
                Err(e) => ok(json!({ "content": [{ "type": "text", "text": e }], "isError": true })),
            }
        }
        other => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("unknown method {other}") } }),
    })
}

pub fn serve() {
    let mut s = Session::default();
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(m) => answer(&mut s, &m),
            Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
        };
        if let Some(r) = reply {
            if writeln!(out, "{r}").and_then(|_| out.flush()).is_err() {
                return;
            }
        }
    }
}
