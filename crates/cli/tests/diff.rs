//! One run against another, from the command line and through the tool for agents.
use serde_json::{json, Value};
use std::{fs, io::Write, process::{Command, Stdio}};

fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("diff").args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap())
}

/// Bells of (time, height), 0.08 min wide.
fn csv(peaks: &[(f64, f64)]) -> String {
    let mut t = String::from("Time (min),Signal (mAU)\n");
    let mut r = 5u64;
    for i in 0..4000 {
        let x = i as f64 * 0.005;
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let y: f64 = peaks.iter().map(|(c, h)| h * (-0.5 * ((x - c) / 0.08f64).powi(2)).exp()).sum();
        t += &format!("{x:.4},{:.5}\n", 1.0 + y + 0.02 * ((r >> 33) as f64 / (1u64 << 31) as f64 - 0.5));
    }
    t
}

#[test]
fn two_runs_from_files_say_what_is_new_and_what_is_gone() {
    let dir = std::env::temp_dir().join(format!("isocratic-diff-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("fresh.csv"), dir.join("=stressed.csv"));
    fs::write(&a, csv(&[(3.0, 40.0), (6.0, 90.0), (9.0, 25.0), (12.0, 60.0), (15.0, 8.0)])).unwrap();
    fs::write(&b, csv(&[(3.1, 40.0), (6.1, 90.0), (9.1, 50.0), (12.1, 60.0), (17.1, 12.0)])).unwrap();
    let (fa, fb) = (a.to_str().unwrap(), b.to_str().unwrap());
    let (code, out) = run(&[fa, fb]);
    assert!(code == 0 && ["3 of 6 peaks differ", "New: 17.00 min", "Gone: 15.00 min", "0.10 min later"].iter().all(|w| out.replace('\n', " ").contains(w)), "{out}");
    assert!(out.lines().all(|l| l.chars().count() <= 80), "{out}");
    let v: Value = serde_json::from_str(&run(&[fa, fb, "--json"]).1).unwrap();
    assert_eq!((v["differ"].as_u64(), v["reference"]["file"].as_str()), (Some(3), Some("fresh.csv")));
    let table = run(&[fa, fb, "--csv"]).1;
    assert_eq!(table.lines().count(), 7, "{table}");
    assert!(table.lines().skip(1).all(|l| !l.contains("null") && !l.starts_with('=')), "{table}");
    assert_eq!(serde_json::from_str::<Value>(&run(&[fa, fb, "--json", "--over", "150"]).1).unwrap()["differ"], 2);
    // What cannot be done is said, and does not end in a table of nothing.
    assert!(run(&[fa]).0 == 2 && run(&[fa, fa]).1.contains("Two runs are needed"));
    assert!(run(&[fa, "/nowhere.csv"]).0 == 1 && run(&[fa, fb, "--over", "much"]).0 == 2);
    assert!(run(&["--demo", "Peptide, heat stress"]).1.contains("Fragment 1-13"));
    assert!(run(&["--demo", "None such"]).1.contains("Antibody, freeze and thaw"));
    // With no name, --demo still shows the default made-up example.
    let (code, out) = run(&["--demo"]);
    assert!(code == 0 && out.replace('\n', " ").contains("Reference") && out.contains("Run "), "{code}: {out}");
    assert!(run(&["--demo", "--json"]).1.contains("\"peaks\""));

    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    for (id, a) in [(1, json!({ "reference": fa, "run": fb })), (2, json!({ "reference": fa }))] {
        writeln!(i, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "compare_two_runs", "arguments": a } })).unwrap();
    }
    drop(i);
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    let r: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let v = &r[0]["result"]["structuredContent"];
    assert_eq!((v["differ"].as_u64(), v["peaks"]["rows"].as_array().map(Vec::len)), (Some(3), Some(6)), "{out}");
    assert_eq!(r[1]["result"]["isError"], true);
}
