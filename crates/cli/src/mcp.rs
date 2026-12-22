//! A Model Context Protocol server: one JSON message per line, in and out.
use crate::session::Session;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::Path;

fn tools() -> Value {
    let file = json!({ "type": "string", "description": "Path to a .cdf, .ch, .csv or .txt file, or a ChemStation .D folder" });
    let tool = |name: &str, about: &str, props: Value, need: &[&str]| json!({ "name": name, "description": about, "inputSchema": { "type": "object", "properties": props, "required": need, "additionalProperties": false }, "annotations": { "readOnlyHint": true, "openWorldHint": false } });
    let num = |d: &str| json!({ "type": "number", "description": d });
    json!([
        tool("read_run", "Say what a chromatography file holds: sample, method, detector signals, time range and SHA-256 fingerprint. Start here with an unknown file.", json!({ "file": file }), &["file"]),
        tool("find_peaks", "Find and integrate the peaks in one run. Returns retention time, height, area, USP plates, tailing, resolution, signal to noise and any warnings. Read the warnings before trusting an area.", json!({ "file": file, "width": num("Width at half height of the narrowest peak, in minutes. Default 0.08"), "from": num("Ignore peaks before this time, in minutes. Use it to skip the solvent front"), "to": num("Ignore peaks after this time, in minutes"), "min_height": num("Smallest height to keep"), "signal": num("Which detector signal, from 0"), "overlap": json!({ "type": "string", "enum": ["drop", "fit"], "description": "How to separate merged peaks: drop cuts at the valley (default), fit solves a curve for each peak, which is closer to the truth when sizes differ a lot" }) }), &["file"]),
        tool("process_sequence", "Process a whole sequence in one step: integrate every run, build a calibration curve per compound, work out amounts in unknowns and test system suitability. Give either a saved project file or the project itself.", json!({ "project_file": { "type": "string", "description": "Path to a saved Isocratic project" }, "project": { "type": "object", "description": "{method: {compounds: [{name, retention_min, window_min}], calibration: {curve: linear|linear_zero|quadratic, weight: none|1/x|1/x2, unit}, integration: {peak_width_min, from_min, to_min, overlap: drop|fit}, void_min, limits}, runs: [{file, role: standard|unknown|check|blank, amount}]}" }, "folder": { "type": "string", "description": "Folder the project's file names are relative to" } }), &[]),
        tool("compare_with_report", "Put our peaks beside the peak table the instrument software saved, with percent differences.", json!({ "folder": { "type": "string", "description": "Path to a .D folder that holds Report.TXT, or to an AIA/ANDI .cdf file that holds a peak table" } }), &["folder"]),
        tool("verify_project", "Check that nobody changed a saved project outside Isocratic: the audit trail, method, amounts and hand edits, and every source file against its fingerprint. Problems found when it was opened before are listed in earlier_problems.", json!({ "project_file": { "type": "string" } }), &["project_file"]),
        tool("run_demo", "Process the built-in synthetic coffee and tea sequence. Useful for learning the output shape. The numbers are invented.", json!({}), &[])
    ])
}

fn call(s: &mut Session, name: &str, a: &Value) -> Result<Value, String> {
    let text = |k: &str| a[k].as_str().ok_or_else(|| format!("{name} needs \"{k}\""));
    match name {
        "read_run" => s.open(text("file")?),
        "find_peaks" => s.peaks(text("file")?, a),
        "process_sequence" if a["project_file"].is_string() => s.process_file(text("project_file")?),
        "process_sequence" if a["project"].is_object() => s.process(&a["project"], Path::new(a["folder"].as_str().unwrap_or("."))),
        "process_sequence" => Err("give project_file or project".into()),
        "compare_with_report" => s.compare(text("folder")?),
        "verify_project" => s.verify_file(text("project_file")?),
        "run_demo" => s.demo(),
        _ => Err(format!("no tool called {name}")),
    }
}

pub fn answer(s: &mut Session, m: &Value) -> Option<Value> {
    let id = m.get("id").filter(|i| !i.is_null())?;
    let ok = |r: Value| json!({ "jsonrpc": "2.0", "id": id, "result": r });
    Some(match m["method"].as_str().unwrap_or("") {
        "initialize" => ok(json!({ "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": { "tools": {} }, "serverInfo": { "name": "isocratic", "version": isocratic_core::VERSION }, "instructions": "Reads and processes chromatography files. Nothing here changes a source file. Times are minutes, areas are signal units times seconds. Report warnings alongside results." })),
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
