//! `isocratic explain` and the agent tool `explain_result`.
use serde_json::{json, Value};
use std::{fs, io::Write, process::{Command, Stdio}};

const REAL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures/agilent_hplc.cdf");

fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}
fn ask(arguments: Value) -> Value {
    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    writeln!(c.stdin.take().unwrap(), "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "explain_result", "arguments": arguments } })).unwrap();
    serde_json::from_slice::<Value>(&c.wait_with_output().unwrap().stdout).unwrap()["result"].clone()
}

/// Five standards of which the fourth holds 39 where its label says 50, and a sample that holds 20.
fn assay(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("isocratic-steady-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut runs = vec![];
    for (file, holds, says) in [("s1", 5.0, Some(5)), ("s2", 10.0, Some(10)), ("s3", 25.0, Some(25)), ("s4", 39.0, Some(50)), ("s5", 100.0, Some(100)), ("tea", 20.0, None)] {
        let text: String = (0..2000).map(|i| { let t = i as f64 * 0.005; format!("{t:.3},{:.6}\n", 1.0 + 0.01 * (i as f64 * 1.7).sin() + 8.0 * holds * (-0.5 * ((t - 5.0) / 0.08f64).powi(2)).exp()) }).collect();
        fs::write(dir.join(format!("{file}.csv")), format!("Time (min),UV (mAU)\n{text}")).unwrap();
        let hash = serde_json::from_str::<Value>(&run(&["read", dir.join(format!("{file}.csv")).to_str().unwrap(), "--json"]).1).unwrap()["sha256"].clone();
        runs.push(json!({ "file": format!("{file}.csv"), "sha256": hash, "role": if says.is_some() { "standard" } else { "unknown" }, "amount": says }));
    }
    let p = dir.join("p.json");
    fs::write(&p, json!({ "method": { "compounds": [{ "name": "Caffeine", "retention_min": 5.0 }], "calibration": { "unit": "mg/L" } }, "runs": runs, "trail": [] }).to_string()).unwrap();
    p
}

#[test]
fn a_result_is_taken_apart_at_the_terminal() {
    let p = assay("cli");
    let file = p.to_str().unwrap();
    let (code, out, _) = run(&["explain", file, "--run", "tea", "--compound", "caffeine"]);
    assert_eq!(code, 0);
    // Long lines are folded, so the words count and not where a line ends.
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for part in ["Caffeine in tea: ", "Steady. ", "not an error bar", "s4 may not hold what the label says", "The others read it as 39.00 mg/L", "How it came about", "Without s4"] {
        assert!(out.contains(part), "no \"{part}\" in {out}");
    }
    let v: Value = serde_json::from_str(&run(&["explain", file, "--run", "6", "--compound", "Caffeine", "--json"]).1).unwrap();
    assert_eq!(v["agrees"], true);
    let without = v["moves"]["ways"].as_array().unwrap().iter().find(|w| w["what"] == "Without s4").unwrap()["value"].as_f64().unwrap();
    assert!((without - 20.0).abs() < 0.02, "{without}");
    let all: Value = serde_json::from_str(&run(&["explain", file, "--json"]).1).unwrap();
    assert_eq!(all["runs"].as_array().unwrap().len(), 6);
    assert_eq!(all["runs"][5]["peaks"][0]["steady"], "steady");
    fs::remove_dir_all(p.parent().unwrap()).unwrap();
}

#[test]
fn an_agent_gets_the_same() {
    let p = assay("mcp");
    let v = ask(json!({ "project_file": p.to_str().unwrap(), "run": "tea", "compound": "Caffeine" }))["structuredContent"].clone();
    assert_eq!(v["label"]["samples"], json!(["s4"]));
    assert!((v["label"]["implied"][0].as_f64().unwrap() - 39.0).abs() < 0.05);
    let alone = ask(json!({ "file": REAL }))["structuredContent"].clone();
    // One word on every result: the steady ones counted, the others with their reason.
    assert_eq!(alone["columns"].as_array().unwrap().last().unwrap(), "why");
    assert!(alone["steady"].as_str().unwrap().contains(" of 12 results") && !alone["rows"].as_array().unwrap().is_empty(), "{alone}");
    fs::remove_dir_all(p.parent().unwrap()).unwrap();
}

#[test]
fn slips_get_a_plain_answer() {
    let no = |args: &[&str], code: i32, part: &str| { let r = run(args); assert_eq!(r.0, code, "{args:?} {r:?}"); assert!(r.2.contains(part), "{args:?}: {}", r.2) };
    no(&["explain"], 2, "needs a project or a run");
    no(&["explain", REAL, "--at"], 2, "needs a value");
    no(&["explain", REAL, "--at", "NaN"], 2, "--at needs a time");
    no(&["explain", REAL, "--what", "x"], 2, "no option --what");
    no(&["explain", REAL, "--at", "9999"], 1, "no peak covers");
    no(&["explain", REAL, "--run", "Nobody", "--at", "3"], 1, "no run is called");
    no(&["explain", "/nowhere.json"], 1, "nowhere");
    assert_eq!(ask(json!({}))["isError"], true);
    assert_eq!(ask(json!({ "file": REAL, "run": 1 }))["isError"], true);
}

#[test]
fn sound_standards_leave_no_word_about_labels() {
    let v: Value = serde_json::from_str(&run(&["explain", "demo", "--run", "Filter coffee", "--compound", "Caffeine", "--json"]).1).unwrap();
    assert_eq!(v["label"], Value::Null, "nothing is wrong, so there is nothing to read");
}
