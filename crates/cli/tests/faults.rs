//! The faults found in the trust review, checked from the outside.
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf, process::{Command, Stdio}};

const BIN: &str = env!("CARGO_BIN_EXE_isocratic");

struct Case(PathBuf);
impl Case {
    fn new(name: &str) -> Case {
        let p = std::env::temp_dir().join(format!("isocratic-faults-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Case(p)
    }
    fn at(&self, name: &str) -> String { self.0.join(name).to_string_lossy().into_owned() }
    fn write(&self, name: &str, text: impl AsRef<[u8]>) { fs::write(self.0.join(name), text).unwrap() }
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let o = Command::new(BIN).current_dir(&self.0).args(args).output().unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    }
    fn json(&self, args: &[&str]) -> Value {
        let (_, out, err) = self.run(args);
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{args:?}: {e}: {out} {err}"))
    }
}
impl Drop for Case {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

/// Peaks at known places with known areas, ten minutes long, with a little regular ripple.
fn trace(peaks: &[(f64, f64)]) -> String {
    const WIDE: f64 = 0.04;
    let mut t = String::from("Time (min),UV (mAU)\n");
    for i in 0..3000 {
        let x = i as f64 / 300.0;
        let y: f64 = peaks.iter().map(|(at, area)| area / (60.0 * WIDE * (2.0 * std::f64::consts::PI).sqrt()) * (-0.5 * ((x - at) / WIDE).powi(2)).exp()).sum();
        t += &format!("{x:.5},{:.6}\n", 2.0 + y + 0.004 * ((i * 7919 % 101) as f64 / 50.0 - 1.0));
    }
    t
}

fn standards(p: &Case) -> Vec<Value> {
    let mut v = vec![];
    for (name, amount, area) in [("std10", 10.0, 100.0), ("std20", 20.0, 200.0), ("std30", 30.0, 300.0)] {
        p.write(&format!("{name}.csv"), trace(&[(3.0, area)]));
        v.push(json!({ "file": format!("{name}.csv"), "sample": name, "role": "standard", "amount": amount }));
    }
    v
}

fn failure_counts(csv: &str) -> (usize, usize) {
    let mut passed = 0;
    let mut failed = 0;
    for line in csv.lines().skip(1) {
        // The last cell is the result; earlier cells may be quoted and hold commas.
        let cell = line.rsplit(',').next().unwrap_or("").trim().trim_matches('"');
        match cell {
            "passed" => passed += 1,
            "failed" => failed += 1,
            _ => {}
        }
    }
    (passed, failed)
}

fn mcp(p: &Case, calls: &[(&str, Value)]) -> Vec<Value> {
    let mut c = Command::new(BIN).current_dir(&p.0).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    for (n, (name, args)) in calls.iter().enumerate() {
        writeln!(i, "{}", json!({ "jsonrpc": "2.0", "id": n + 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).unwrap();
    }
    drop(i);
    let out = c.wait_with_output().unwrap().stdout;
    let mut all: Vec<Value> = String::from_utf8(out).unwrap().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|r| r["id"].is_u64()).collect();
    all.sort_by_key(|r| r["id"].as_u64().unwrap_or(0));
    all.into_iter().map(|r| r["result"].clone()).collect()
}


#[test]
fn checks_table_reconciles_with_the_engine_tally() {
    let p = Case::new("checks");
    let mut runs = standards(&p);
    p.write("sample.csv", trace(&[(3.0, 150.0)]));
    p.write("driftstd.csv", trace(&[(3.0, 220.0)]));
    // The last standard is ten percent high, so the standards drift and fail the one percent limit.
    runs.push(json!({ "file": "sample.csv", "sample": "sample" }));
    runs.push(json!({ "file": "driftstd.csv", "sample": "driftstd", "role": "standard", "amount": 20.0 }));
    let drift = json!({
        "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }], "calibration": { "unit": "mg/L" }, "limits": { "max_drift_percent": 1.0 } },
        "runs": runs
    });
    p.write("drift.json", drift.to_string());
    let json = p.json(&["process", "drift.json", "--json"]);
    let (want_p, want_f) = (json["passed"].as_u64().unwrap() as usize, json["failed"].as_u64().unwrap() as usize);
    assert!(want_f >= 1 && json["drift"].as_array().is_some_and(|d| d.iter().any(|x| x["pass"] == false)), "{json}");
    let table = p.run(&["table", "drift.json", "checks"]).1;
    assert_eq!(failure_counts(&table), (want_p, want_f), "{table}");
    assert!(table.contains("Drift of the standards, %"), "{table}");
    // The agent tool writes the same checks table, drift included.
    let r = mcp(&p, &[("export_table", json!({ "project_file": p.at("drift.json"), "what": "checks", "save_as": p.at("drift.checks.csv") }))]);
    assert_ne!(r[0]["isError"], true, "{}", r[0]);
    let written = fs::read_to_string(p.at("drift.checks.csv")).unwrap();
    assert_eq!(failure_counts(&written), (want_p, want_f), "{written}");
    assert!(written.contains("Drift of the standards, %"), "{written}");

    // A content uniformity failure is a check too, and is counted by the engine.
    let mut runs = standards(&p);
    for k in 0..10 {
        let area = if k == 9 { 400.0 } else { 150.0 };
        p.write(&format!("tablet{k}.csv"), trace(&[(3.0, area)]));
        runs.push(json!({ "file": format!("tablet{k}.csv"), "sample": format!("tablet{k}"), "prep": { "volumes": [1], "label_claim": 15.0 } }));
    }
    let uniform = json!({
        "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }], "calibration": { "unit": "mg/L" }, "uniformity": { "compound": "A" } },
        "runs": runs
    });
    p.write("uniform.json", uniform.to_string());
    let json = p.json(&["process", "uniform.json", "--json"]);
    assert_eq!(json["uniformity"]["pass"], false, "{json}");
    let (want_p, want_f) = (json["passed"].as_u64().unwrap() as usize, json["failed"].as_u64().unwrap() as usize);
    let table = p.run(&["table", "uniform.json", "checks"]).1;
    assert_eq!(failure_counts(&table), (want_p, want_f), "{table}");
    assert!(table.contains("Content uniformity"), "{table}");

    // And the built-in demo reconciles as well.
    let json = p.json(&["demo", "--json"]);
    let (want_p, want_f) = (json["passed"].as_u64().unwrap() as usize, json["failed"].as_u64().unwrap() as usize);
    let table = p.run(&["table", "demo", "checks"]).1;
    assert_eq!(failure_counts(&table), (want_p, want_f), "{table}");
}

#[test]
fn bracketing_without_bracket_decisions_still_shows_the_curve_r2() {
    let p = Case::new("brackets");
    let mut runs = vec![];
    for (set, bump) in [("set1", 0.0), ("set2", 1.0)] {
        for (amount, area) in [(10.0, 100.0), (20.0, 200.0), (30.0, 300.0)] {
            let file = format!("{set}_{amount}.csv");
            p.write(&file, trace(&[(3.0, area + bump)]));
            runs.push(json!({ "file": file, "sample": file.trim_end_matches(".csv"), "role": "standard", "amount": amount }));
        }
        if set == "set1" {
            p.write("between.csv", trace(&[(3.0, 150.0)]));
            runs.push(json!({ "file": "between.csv", "sample": "between" }));
        }
    }
    let project = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }], "calibration": { "unit": "mg/L", "bracketing": "each" } }, "runs": runs });
    p.write("brackets.json", project.to_string());
    let table = p.run(&["table", "brackets.json", "checks"]).1;
    let rows = table.lines().filter(|l| l.contains("R2 of the curve")).count();
    assert_eq!(rows, 1, "no bracket decisions yet, so the pooled fit stands as before: {table}");
}

#[test]
fn amounts_and_peaks_use_the_dilution_the_engine_used() {
    let p = Case::new("dilution");
    let mut runs = standards(&p);
    let body = trace(&[(3.0, 150.0)]);
    let (head, rest) = body.split_once('\n').unwrap();
    let factor = format!("Channel\tUV\nSample Name\tLot 4\nDilution Factor\t10\n{}\n{}", head.replace(',', "\t"), rest.replace(',', "\t"));
    p.write("factor.txt", factor);
    runs.push(json!({ "file": "factor.txt", "sample": "Lot 4" }));
    let project = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }], "calibration": { "unit": "mg/L" } }, "runs": runs });
    p.write("factor.json", project.to_string());
    let amounts = p.run(&["table", "factor.json", "amounts"]).1;
    let header: Vec<&str> = amounts.lines().next().unwrap().split(',').collect();
    let at = header.iter().position(|h| *h == "Dilution").unwrap();
    let row: Vec<&str> = amounts.lines().last().unwrap().split(',').collect();
    assert_eq!(row[at], "10", "{amounts}");
    let peaks = p.run(&["table", "factor.json", "peaks"]).1;
    let header: Vec<&str> = peaks.lines().next().unwrap().split(',').collect();
    let at = header.iter().position(|h| *h == "Dilution").unwrap();
    let row = peaks.lines().skip(1).find(|l| l.starts_with("4,")).unwrap_or_else(|| panic!("{peaks}"));
    let cells: Vec<&str> = row.split(',').collect();
    assert_eq!(cells[at], "10", "{peaks}");
}

#[test]
fn detail_shows_the_verdict_and_the_failed_check() {
    let p = Case::new("detail");
    let mut runs = standards(&p);
    p.write("unknown.csv", trace(&[(3.0, 150.0)]));
    runs.push(json!({ "file": "unknown.csv", "sample": "unknown" }));
    let eachopen = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }], "calibration": { "unit": "mg/L", "bracketing": "each" } }, "runs": runs.clone() });
    p.write("eachopen.json", eachopen.to_string());
    let (_, out, err) = p.run(&["process", "eachopen.json", "--run", "4"]);
    assert!(out.contains("not usable") && out.contains("no standard after it"), "verdict and reason missing: {out} {err}");

    let mut runs = standards(&p);
    p.write("qc.csv", trace(&[(3.0, 100.0)]));
    p.write("unknown.csv", trace(&[(3.0, 150.0)]));
    runs.push(json!({ "file": "qc.csv", "sample": "qc", "role": "check", "amount": 20.0 }));
    runs.push(json!({ "file": "unknown.csv", "sample": "unknown" }));
    let badqc = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }], "calibration": { "unit": "mg/L" } }, "runs": runs });
    p.write("badqc.json", badqc.to_string());
    let (code, out, err) = p.run(&["process", "badqc.json", "--run", "5"]);
    assert_eq!(code, 3, "{out} {err}");
    assert!(out.contains("not usable") && out.contains("too far from the stated amount"), "verdict reason missing: {out}");
    assert!(out.contains("Error %") && out.contains("qc"), "failed check missing: {out}");
}

#[test]
fn impurity_numbers_match_and_every_suggestion_runs() {
    let p = Case::new("impure");
    let mut runs = standards(&p);
    p.write("impure.csv", trace(&[(3.0, 100.0), (5.0, 20.0)]));
    runs.push(json!({ "file": "impure.csv", "sample": "impure" }));
    let project = json!({
        "method": {
            "compounds": [{ "name": "A", "retention_min": 3.0 }],
            "calibration": { "unit": "mg/L" },
            "related": { "main": "A", "against": "main", "limit_percent": 1.0, "limit_total_percent": 2.0, "threshold_percent": 0.1 }
        },
        "runs": runs
    });
    p.write("impure.json", project.to_string());
    let (code, detail, _) = p.run(&["process", "impure.json", "--run", "4"]);
    assert_eq!(code, 3, "{detail}");
    let at = detail.find("\nImpurities\n").unwrap_or_else(|| panic!("{detail}"));
    let section = &detail[at..];
    let rows: Vec<Vec<&str>> = section.lines().skip_while(|l| *l != "  peaks").skip(2).map(|l| l.split_whitespace().collect()).collect();
    assert!(rows.iter().any(|r| r.first() == Some(&"A") && r.get(1) == Some(&"1")), "{section}");
    assert!(rows.iter().any(|r| r.first() == Some(&"2") && r.iter().any(|t| *t == "5.000")), "{section}");
    assert!(!rows.iter().any(|r| r.first() == Some(&"0")), "counted from 0: {section}");

    let (code, full, _) = p.run(&["process", "impure.json"]);
    assert_eq!(code, 3, "{full}");
    for prefix in ["To see why:", "To see it:"] {
        let line = full.lines().find(|l| l.starts_with(prefix)).unwrap_or_else(|| panic!("no {prefix}: {full}"));
        assert!(!line.contains("Peak at 5.000 min"), "{line}");
        let command = line.split("isocratic ").nth(1).unwrap_or_else(|| panic!("{line}"));
        let args: Vec<&str> = command.split_whitespace().collect();
        let out = Command::new(BIN).current_dir(&p.0).args(&args).output().unwrap();
        assert!(out.status.success(), "{line}: {} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
    // The agent's suggestion names the numbered peak, and that look call works.
    let r = mcp(&p, &[
        ("process_sequence", json!({ "project": project, "folder": p.0 })),
        ("look", json!({ "project": project, "folder": p.0, "run": 4, "peak": 2 })),
    ]);
    let next = r[0]["structuredContent"]["next"].as_array().cloned().unwrap_or_default();
    assert!(next.iter().any(|s| s.as_str().is_some_and(|t| t.contains("run 4 and peak 2"))), "{next:?}");
    assert_ne!(r[1]["isError"], true, "{}", r[1]);
}

#[test]
fn saving_leaves_no_temporary_files() {
    let p = Case::new("save");
    let mut runs = standards(&p).into_iter().take(1).collect::<Vec<_>>();
    p.write("sample.csv", trace(&[(3.0, 150.0)]));
    runs.push(json!({ "file": "sample.csv", "sample": "sample" }));
    let project = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }] }, "runs": runs });
    p.write("p.json", project.to_string());
    let (code, out, err) = p.run(&["save", "p.json", "out.isocratic"]);
    assert_eq!(code, 0, "{out} {err}");
    let saved = fs::read(p.at("out.isocratic")).unwrap();
    let names: Vec<String> = fs::read_dir(&p.0).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(names.contains(&"out.isocratic".to_string()) && !names.iter().any(|n| n.ends_with(".tmp")), "{names:?}");
    let (code, _, _) = p.run(&["save", "p.json", "out.isocratic"]);
    assert_eq!(code, 1);
    assert_eq!(fs::read(p.at("out.isocratic")).unwrap(), saved, "an existing file is never replaced");
    let names: Vec<String> = fs::read_dir(&p.0).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(!names.iter().any(|n| n.ends_with(".tmp")), "{names:?}");
}
