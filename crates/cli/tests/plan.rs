//! `isocratic plan` and the agent tool `plan_gradient`.
use isocratic_core::engine::Engine;
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf, process::{Command, Stdio}};

fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}
fn ask(arguments: Value) -> (bool, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    writeln!(c.stdin.take().unwrap(), "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "plan_gradient", "arguments": arguments } })).unwrap();
    let v = serde_json::from_slice::<Value>(&c.wait_with_output().unwrap().stdout).unwrap();
    (v["error"].is_object() || v["result"]["isError"] == true, v.to_string())
}

/// The three example scouting runs as files, and what to ask about them.
fn scouting(name: &str) -> (PathBuf, Value) {
    let dir = std::env::temp_dir().join(format!("isocratic-plan-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let d = Engine::default().call("plan_demo", json!({}), &[]).unwrap();
    let runs: Vec<Value> = d["runs"].as_array().unwrap().iter().enumerate().map(|(i, r)| {
        fs::write(dir.join(format!("{i}.csv")), r["text"].as_str().unwrap()).unwrap();
        json!({ "file": format!("{i}.csv"), "program": r["program"] })
    }).collect();
    (dir, json!({ "dead_min": 1.0, "dwell_min": 0.8, "runs": runs }))
}

#[test]
fn a_plan_from_files_at_the_terminal() {
    let (dir, p) = scouting("cli");
    let f = dir.join("plan.json");
    fs::write(&f, p.to_string()).unwrap();
    let (code, said, _) = run(&["plan", f.to_str().unwrap()]);
    assert_eq!(code, 0);
    for part in ["keep every pair apart in both models", "run it to confirm", "35% at 0 min, 95% at 3.3 min", "Proposed from areas and order"] {
        assert!(said.contains(part), "no \"{part}\" in {said}");
    }
    // The matches come back, so they can be corrected and handed in again. The answer is then the same.
    let full: Value = serde_json::from_str(&run(&["plan", f.to_str().unwrap(), "--json"]).1).unwrap();
    assert_eq!(full["plan"]["compounds"].as_array().unwrap().len(), 8);
    fs::write(&f, full["plan"].to_string()).unwrap();
    let again: Value = serde_json::from_str(&run(&["plan", f.to_str().unwrap(), "--json"]).1).unwrap();
    assert_eq!((&again["map"]["words"], &again["map"]["fastest"]["program"]), (&full["map"]["words"], &full["map"]["fastest"]["program"]));
    assert!(again["matches"].is_null());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_agent_gets_a_plan_or_hears_what_is_missing() {
    let (dir, mut p) = scouting("agent");
    for r in p["runs"].as_array_mut().unwrap() {
        r["file"] = json!(dir.join(r["file"].as_str().unwrap()));
    }
    let (bad, said) = ask(p.clone());
    assert!(!bad && said.contains("keep every pair apart") && said.contains("unsure_matches"), "{said}");
    assert!(said.len() < 12_000, "{} characters", said.len());
    let mut q = p.clone();
    q.as_object_mut().unwrap().remove("dwell_min");
    let (bad, said) = ask(q);
    assert!(bad && said.contains("dwell_min"), "{said}");
    p["runs"][0].as_object_mut().unwrap().remove("file");
    let (bad, said) = ask(p);
    assert!(bad && said.contains("give compounds, or a file for every run"), "{said}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_example_in_the_help_fits_what_is_asked_for() {
    let example: Value = serde_json::from_str(&run(&["help", "plan"]).1).unwrap();
    let f = std::env::temp_dir().join(format!("isocratic-plan-example-{}.json", std::process::id()));
    fs::write(&f, example.to_string()).unwrap();
    // Everything in it is known. Only its files are not there.
    let (code, _, wrong) = run(&["plan", f.to_str().unwrap()]);
    assert!(code == 1 && wrong.contains("fast.cdf"), "{wrong}");
    fs::remove_file(f).unwrap();
}
