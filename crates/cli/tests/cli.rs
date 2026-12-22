use serde_json::{json, Value};
use std::{fs, io::Write, process::{Command, Stdio}};

fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap())
}

#[test]
fn agents_can_list_and_call_every_tool() {
    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    for m in [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "run_demo", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "read_run", "arguments": { "file": "/nowhere.cdf" } } }),
    ] {
        writeln!(i, "{m}").unwrap();
    }
    writeln!(i, "not json").unwrap();
    drop(i);
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    let r: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(r.len(), 5, "{out}");
    assert_eq!(r[1]["result"]["tools"].as_array().unwrap().len(), 6);
    assert_eq!(r[2]["result"]["structuredContent"]["failed"], 1);
    assert_eq!(r[3]["result"]["isError"], true);
    assert_eq!(r[4]["error"]["code"], -32700);
}

#[test]
fn projects_process_and_tampering_is_refused() {
    let dir = std::env::temp_dir().join(format!("isocratic-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let csv: String = (0..2000).map(|i| { let t = i as f64 * 0.005; format!("{t:.3},{:.6}\n", 1.0 + 80.0 * (-0.5 * ((t - 5.0) / 0.08f64).powi(2)).exp()) }).collect();
    fs::write(dir.join("a.csv"), format!("min,mAU\n{csv}")).unwrap();
    let seen = run(&["read", dir.join("a.csv").to_str().unwrap(), "--json"]);
    let hash = serde_json::from_str::<Value>(&seen.1).unwrap()["sha256"].clone();
    let p = dir.join("p.json");
    fs::write(&p, json!({ "method": { "compounds": [{ "name": "A", "retention_min": 5.0 }] }, "runs": [{ "file": "a.csv", "role": "unknown", "sha256": hash }], "trail": [] }).to_string()).unwrap();
    let (code, out) = run(&["process", p.to_str().unwrap(), "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["runs"][0]["amounts"][0]["peak"], 0);
    assert_eq!(run(&["verify", p.to_str().unwrap()]).0, 1, "nothing vouches for a project without a trail");
    let mut project: Value = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
    let mut engine = isocratic_core::engine::Engine::default();
    let sealed = engine.call("seal", project.clone(), &[]).unwrap()["contents"].clone();
    project["trail"] = json!([engine.call("record", json!({ "previous": "", "entry": { "action": "Save project", "contents": sealed } }), &[]).unwrap()]);
    fs::write(&p, project.to_string()).unwrap();
    assert_eq!(run(&["verify", p.to_str().unwrap()]).0, 0);
    fs::write(dir.join("a.csv"), format!("min,mAU\n0.001,1\n{csv}").replace("0.000,1.000000\n", "")).unwrap();
    assert_eq!(run(&["process", p.to_str().unwrap()]).0, 1);
    assert_eq!(run(&["verify", p.to_str().unwrap()]).0, 1);
    assert_eq!(run(&["peaks"]).0, 2);
    fs::remove_dir_all(dir).unwrap();
}
