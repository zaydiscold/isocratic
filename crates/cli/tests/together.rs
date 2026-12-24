use serde_json::{json, Value};
use std::{fs, io::Write, process::{Command, Stdio}};

fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("together").args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

#[test]
fn the_terminal_names_the_odd_runs() {
    let (code, out, _) = run(&["--demo"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("26 of 30 runs agree."), "{out}");
    for word in ["09 Tablet", "0.24 min late", "13 Tablet", "Baseline raised", "17 Tablet", "24 Tablet", "New peak at 6.09", "earlier with every run"] {
        assert!(out.contains(word), "{word}: {out}");
    }
    let (_, table, _) = run(&["--demo", "--table"]);
    let rows: Vec<&str> = table.lines().collect();
    assert_eq!(rows.len(), 31);
    let wide = rows[0].split(',').count();
    assert!(rows.iter().all(|r| r.split(',').count() == wide));
    assert!(rows[0].starts_with("Run,File,") && rows[0].contains(" min"));
}

#[test]
fn folders_files_and_mistakes() {
    let dir = std::env::temp_dir().join(format!("isocratic-together-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let trace = |h: f64| -> String { "min,mAU\n".to_string() + &(0..1500).map(|i| { let t = i as f64 * 0.005; let bell = |c: f64| (-0.5 * ((t - c) / 0.05f64).powi(2)).exp(); format!("{t:.3},{:.4}\n", 1.0 + h * bell(2.0) + 60.0 * bell(4.0) + 30.0 * bell(5.5) + (i * 7919 % 17) as f64 * 0.005) }).collect::<String>() };
    for i in 0..6 {
        fs::write(dir.join(format!("lot{i}.csv")), trace(40.0)).unwrap();
    }
    fs::write(dir.join("strange.csv"), trace(90.0)).unwrap();
    fs::write(dir.join("note.txt"), "not a run").unwrap();
    let d = dir.to_str().unwrap();
    let (code, out, _) = run(&[d, "--json", "--reference", "LOT"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, v["reference"].as_array().unwrap().len()), (0, 6));
    assert_eq!(v["not_read"].as_array().unwrap().len(), 1);
    let odd: Vec<&Value> = v["runs"].as_array().unwrap().iter().filter(|r| r["agrees"] == false).collect();
    assert_eq!(odd.len(), 1, "{out}");
    assert_eq!(odd[0]["file"], "strange.csv");
    assert_eq!(run(&[d, "--reference", "nobody"]).0, 1);
    assert_eq!(run(&[d, "--from", "soon"]).0, 2);
    assert_eq!(run(&[d, "--colour"]).0, 2);
    assert_eq!(run(&["/nowhere", "/nowhere2"]).0, 1);
    assert!(run(&[]).0 == 2 && run(&["--help"]).1.contains("--reference"));

    // The same through the tool for agents: short, and it says who chose the reference.
    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    for (id, a) in [(1, json!({ "files": [d], "reference": ["lot"] })), (2, json!({ "files": "x" })), (3, json!({ "files": [] }))] {
        writeln!(i, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "compare_runs", "arguments": a } })).unwrap();
    }
    drop(i);
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    let r: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let short = &r[0]["result"]["structuredContent"];
    assert_eq!(short["differ"].as_array().unwrap().len(), 1, "{out}");
    assert_eq!(short["reference"], "chosen by you");
    assert!(short.to_string().len() < 1500, "{short}");
    assert_eq!(r[1]["result"]["isError"], true);
    assert_eq!(r[2]["result"]["isError"], true);
}
