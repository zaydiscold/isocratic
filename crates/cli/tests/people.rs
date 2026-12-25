//! Three people at the program: a chemist who is new to the terminal, somebody who writes scripts,
//! and an agent. Every test here is a place where one of them got stuck.
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Write}, path::PathBuf, process::{Command, Output, Stdio}, time::{Duration, Instant}};

const BIN: &str = env!("CARGO_BIN_EXE_isocratic");
const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures/");

/// A folder of its own for each test, gone again at the end.
struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> Place {
        let p = std::env::temp_dir().join(format!("isocratic-people-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Place(p)
    }
    fn at(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
    fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        fs::create_dir_all(self.0.join(name).parent().unwrap()).unwrap();
        fs::write(self.0.join(name), text).unwrap();
    }
    /// Runs the program inside this folder.
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        told(Command::new(BIN).current_dir(&self.0).args(args).output().unwrap())
    }
    fn json(&self, args: &[&str]) -> Value {
        let (_, out, err) = self.run(args);
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{args:?}: {e}: {out} {err}"))
    }
    /// Asks the agent server one thing after another, in this folder.
    fn ask(&self, asked: &[(&str, Value)]) -> Vec<Value> {
        let mut c = Command::new(BIN).current_dir(&self.0).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut i = c.stdin.take().unwrap();
        for (n, (name, a)) in asked.iter().enumerate() {
            writeln!(i, "{}", json!({ "jsonrpc": "2.0", "id": n, "method": "tools/call", "params": { "name": name, "arguments": a } })).unwrap();
        }
        drop(i);
        String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap().lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["result"].clone()).collect()
    }
}
impl Drop for Place {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}
fn told(o: Output) -> (i32, String, String) {
    (o.status.code().unwrap_or(-1), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

/// Peaks at known places with known areas (mAU x s) on a flat line, ten minutes long.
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

/// Standards of 5, 10, 25 and 50, a check of 25, a blank and three samples, by names a lab would
/// use. A is at 3 min with 40 per unit, B at 5 min with 60. Lot B holds something at 7 min.
fn assay(p: &Place, folder: &str) {
    let both = |a: f64| vec![(3.0, 40.0 * a), (5.0, 60.0 * a)];
    p.write(&format!("{folder}/01_Blank.csv"), trace(&[]));
    for (name, a) in [("02_STD1_5ugmL", 5.0), ("03_STD2_10ugmL", 10.0), ("04_STD3_25ugmL", 25.0), ("05_STD4_50ugmL", 50.0), ("06_QC1_25ugmL", 25.0), ("07_Lot A", 20.0), ("09_Lot C", 30.0)] {
        p.write(&format!("{folder}/{name}.csv"), trace(&both(a)));
    }
    p.write(&format!("{folder}/08_Lot B.csv"), trace(&[(3.0, 1000.0), (5.0, 1500.0), (7.0, 100.0)]));
}
fn method() -> Value {
    json!({ "compounds": [{ "name": "A", "retention_min": 3.0 }, { "name": "B", "retention_min": 5.0 }] })
}

// The chemist ----------------------------------------------------------

#[test]
fn a_file_alone_is_enough() {
    let p = Place::new("bare");
    p.write("my run.csv", trace(&[(3.0, 500.0)]));
    p.write("p.json", json!({ "runs": [{ "file": "my run.csv" }] }).to_string());
    let (code, out, _) = p.run(&["my run.csv"]);
    assert!(code == 0 && out.contains("1 peak. Times in min, areas in mAU × s"), "{out}");
    // The area that was put in, 500, and its place in the list from 1.
    let row: Vec<&str> = out.lines().find(|l| l.trim_start().starts_with("1  ")).unwrap().split_whitespace().collect();
    assert_eq!(row[1], "3.000");
    assert!((row[2].parse::<f64>().unwrap() - 500.0).abs() < 1.0, "{out}");
    assert!(p.run(&["."]).1.contains("probably a"));
    assert!(p.run(&["p.json"]).1.contains("Nothing was tested"));
    // What people type before they know better.
    for (args, says) in [(&["plot", "my run.csv"][..], "Did you mean \"look\"?"), (&["peeks", "my run.csv"], "Did you mean \"peaks\"?"), (&["my", "run.csv"], "put quotes around it: \"my run.csv\""), (&["read", "my", "run.csv"], "quotes"), (&["--fast"], "no option --fast"), (&["peaks", "my run.csv", "--witdh", "1"], "Did you mean --width?")] {
        let (code, _, err) = p.run(args);
        assert!(code == 2 && err.contains(says) && err.lines().count() == 1, "{args:?}: {code} {err}");
    }
    for args in [&["--version"][..], &["-V"], &["-v"], &["version"]] {
        assert_eq!(p.run(args).1, format!("isocratic {}\n", isocratic_core::VERSION));
    }
    assert!(p.run(&["help", "look"]).1.contains("--panels") && p.run(&["look", "--help"]).1.contains("--panels"));
    assert!(p.run(&["help", "lok"]).2.contains("Did you mean \"look\"?"));
}

#[test]
fn a_wrong_name_gets_the_right_one_back() {
    let p = Place::new("names");
    p.write("04_STD3_25ugmL.csv", trace(&[(3.0, 500.0)]));
    p.write("p.json", "{}");
    for (args, says) in [
        (&["peaks", "04_STD3_25ugmL"][..], "Did you mean \"04_STD3_25ugmL.csv\"?"), (&["peaks", "04_STD3_25ugml.cvs"], "Did you mean \"04_STD3_25ugmL.csv\"?"), (&["peaks", "zzz.cdf"], "It was looked for in"), (&["peaks", "data/a.cdf"], "there is no folder data"),
        (&["process", "04_STD3_25ugmL.csv"], "this is one run, not a project"), (&["verify", "04_STD3_25ugmL.csv"], "this is one run"), (&["save", ".", "x.isocratic"], "this is a folder, not a project"), (&["peaks", "p.json"], "this is a project, not one run. Use isocratic process"), (&["read", "."], "Use isocratic folder"),
        (&["export", "04_STD3_25ugmL.csv", "out/x.xlsx"], "there is no folder out"), (&["peaks", "*.cdf"], "nothing here has a name like that"),
    ] {
        let (code, _, err) = p.run(args);
        assert!(code == 1 && err.contains(says) && !err.contains("os error"), "{args:?}: {code} {err}");
        // An agent has tools of another name. A person at the terminal has never heard of them.
        assert!(!err.contains("read_folder") && !err.contains("process_sequence"), "{err}");
    }
    // As it arrives from a Windows shell, which leaves the star to the program.
    assert!(p.run(&["peaks", "*.csv"]).1.contains("1 peak."));
}

#[cfg(unix)]
#[test]
fn a_closed_door_is_named_in_words() {
    use std::os::unix::fs::PermissionsExt;
    let p = Place::new("closed");
    p.write("a.csv", trace(&[(3.0, 500.0)]));
    fs::set_permissions(p.0.join("a.csv"), fs::Permissions::from_mode(0)).unwrap();
    // The administrator may read everything, and then there is nothing to see.
    if fs::read(p.0.join("a.csv")).is_err() {
        let (code, _, err) = p.run(&["peaks", "a.csv"]);
        assert!(code == 1 && err.contains("Check the permissions") && !err.contains("os error"), "{err}");
    }
}

#[test]
fn what_failed_stands_at_the_top_and_all_of_it_fits() {
    let p = Place::new("screen");
    let (code, out, _) = p.run(&["process", "demo"]);
    assert_eq!(code, 3);
    assert!(out.starts_with("1 of 164 checks failed.") && out.lines().take(6).any(|l| l.contains("Run 14") && l.contains("Theophylline")), "{out}");
    // What to type next works as it stands.
    let next: Vec<&str> = out.lines().find_map(|l| l.strip_prefix("To see why:")).unwrap().split_whitespace().skip(1).collect();
    assert!(p.run(&next).1.starts_with("Theophylline in Check 10 mg per L"));
    assay(&p, "data");
    p.write("data/p.json", json!({ "method": method(), "runs": [{ "file": "02_STD1_5ugmL.csv", "role": "standard", "amount": 5 }, { "file": "05_STD4_50ugmL.csv", "role": "standard", "amount": 50 }, { "file": "08_Lot B.csv" }] }).to_string());
    let real = format!("{FILES}agilent_hplc.cdf");
    for args in [&["demo"][..], &["demo", "--run", "9"], &["process", "data/p.json"], &["peaks", &real], &["compare", &real], &["read", &real], &["data"], &["explain", "demo"], &["explain", "demo", "--run", "9", "--compound", "Caffeine"], &["together", "--demo"], &["plan", "demo"], &["look", "demo", "--run", "9"]] {
        let (_, out, err) = p.run(args);
        // Only a name that is long by itself may stand out.
        out.lines().filter(|l| !l.contains(&real)).for_each(|l| assert!(l.chars().count() <= 80, "{args:?}: {l}"));
        assert!(!out.contains("retention_min") && !out.contains("rows:"), "{args:?}: {out} {err}");
    }
    assert!(p.run(&["look", "demo", "--run", "9"]).2.contains("demo.png already exists"), "a picture is never replaced");
}

/// The number of a peak in one command is the number of that peak in every other.
#[test]
fn a_peak_has_one_number_everywhere() {
    let p = Place::new("number");
    let v = p.json(&["process", "demo", "--json"]);
    let run = &v["runs"][8];
    let a = run["amounts"].as_array().unwrap().iter().find(|a| a["compound"] == "Caffeine").unwrap();
    let n = a["peak"].as_u64().unwrap();
    assert_eq!(run["peaks"][n as usize - 1]["peak"], n);
    assert!((run["peaks"][n as usize - 1]["retention_min"].as_f64().unwrap() - 8.45).abs() < 0.1);
    let seen = p.json(&["look", "demo", "--run", "9", "--peak", &n.to_string(), "--json"]);
    assert!(seen["rows"].as_array().unwrap().iter().any(|r| r[0] == n && r[1] == "Caffeine"), "{seen}");
    // And every run says what its numbers are in.
    assert_eq!((&run["measured_in"], &run["area_unit"]), (&json!("min"), &json!("mAU x s")));
    let full = p.ask(&[("process_sequence", json!({ "project_file": "demo", "detail": "full", "save_as": "full.json" }))]);
    assert_eq!(full[0]["isError"], false);
    let kept: Value = serde_json::from_slice(&fs::read(p.0.join("full.json")).unwrap()).unwrap();
    assert_eq!(kept["runs"][8]["amounts"], run["amounts"]);
}

#[test]
fn an_example_can_be_kept_as_a_file() {
    let p = Place::new("example");
    for what in ["project", "plan"] {
        let (code, out, err) = p.run(&["help", what]);
        assert!(code == 0 && serde_json::from_str::<Value>(&out).is_ok() && err.contains("To start from this example"), "{what}: {out}");
    }
}

// The one who writes scripts -------------------------------------------

/// Every row has as many cells as the heading, quotes and all.
fn grid(csv: &str) -> Vec<Vec<String>> {
    let rows: Vec<Vec<String>> = csv.lines().map(|l| {
        let (mut cells, mut quoted) = (vec![String::new()], false);
        for c in l.chars() {
            match c { '"' => quoted = !quoted, ',' if !quoted => cells.push(String::new()), c => cells.last_mut().unwrap().push(c) }
        }
        cells
    }).collect();
    rows.iter().for_each(|r| assert_eq!(r.len(), rows[0].len(), "{r:?}"));
    rows
}

#[test]
fn a_thousand_files_make_one_table() {
    let p = Place::new("many");
    for i in 1..=30 {
        p.write(&format!("data/run {i}.csv"), if i == 4 { trace(&[]) } else { trace(&[(3.0, 100.0 * i as f64), (6.0, 50.0)]) });
    }
    p.write("data/run 7.csv", "nothing that is a run");
    let (code, out, err) = p.run(&["peaks", "data", "--csv"]);
    assert_eq!(code, 1, "one file could not be read");
    assert!(err.lines().count() == 1 && err.contains("run 7.csv"), "{err}");
    let rows = grid(&out);
    let col = |n: &str| rows[0].iter().position(|h| h == n).unwrap();
    // In the order a person counts, two rows each, and one for the empty and one for the broken run.
    let files: Vec<String> = rows[1..].iter().map(|r| r[col("file")].replace('\\', "/")).collect();
    let mut once = files.clone();
    once.dedup();
    assert_eq!(once, (1..=30).map(|i| format!("data/run {i}.csv")).collect::<Vec<_>>());
    assert_eq!(files.len(), 28 * 2 + 2);
    for r in &rows[1..] {
        let i: f64 = r[0].replace('\\', "/").trim_start_matches("data/run ").trim_end_matches(".csv").parse().unwrap();
        match (i as i32, r[col("peak")].as_str()) {
            (4, k) => assert!(k.is_empty() && r[col("note")].contains("no peak")),
            (7, k) => assert!(k.is_empty() && r[col("note")].contains("could not be read")),
            (_, "1") => assert!((r[col("area")].parse::<f64>().unwrap() / (100.0 * i) - 1.0).abs() < 0.01, "{r:?}"),
            (_, k) => assert_eq!(k, "2"),
        }
    }
    assert_eq!((rows[1][col("measured_in")].as_str(), rows[1][col("area_unit")].as_str()), ("min", "mAU x s"));
    assert_eq!(p.run(&["peaks", "data", "--csv"]).1, out, "the same again, byte for byte");
    // One line of JSON for each run, the broken one included.
    let lines: Vec<Value> = p.run(&["peaks", "data", "--json"]).1.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 30);
    assert!(lines[6]["error"].is_string() && lines[29]["path"].as_str().unwrap().replace('\\', "/") == "data/run 30.csv");
}

#[test]
fn a_run_can_come_through_a_pipe() {
    let p = Place::new("pipe");
    let mut c = Command::new(BIN).current_dir(&p.0).args(["peaks", "-", "--json"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(trace(&[(3.0, 500.0)]).as_bytes()).unwrap();
    let v: Value = serde_json::from_slice(&c.wait_with_output().unwrap().stdout).unwrap();
    assert!((v["peaks"][0]["area"].as_f64().unwrap() - 500.0).abs() < 1.0);
    let (code, _, err) = told(Command::new(BIN).args(["read", "-"]).stdin(Stdio::null()).output().unwrap());
    assert!(code == 1 && err.contains("nothing came in"), "{err}");
    // For the server that same channel carries the protocol. It must never be read as a file.
    let r = p.ask(&[("find_peaks", json!({ "file": "-" })), ("read_run", json!({ "file": "-" }))]);
    assert!(r.len() == 2 && r.iter().all(|r| r["isError"] == true), "{r:?}");
}

#[test]
fn tables_print_and_errors_are_json() {
    let p = Place::new("tables");
    for what in ["amounts", "peaks", "checks", "calibration"] {
        let (code, out, _) = p.run(&["table", "demo", what]);
        assert!(code == 0 && !out.starts_with('\u{feff}') && grid(&out).len() > 5, "{what}: {out}");
    }
    p.write("broken.json", "{");
    p.write("bad.csv", "no run");
    for args in [&["read", "gone.cdf"][..], &["peaks", "bad.csv"], &["spectra", "gone.uv"], &["plan", "gone.json"], &["plan", "broken.json"], &["process", "broken.json"], &["together", "gone.cdf", "gone2.cdf"], &["explain", "gone.json"], &["look", "gone.cdf", "x.png"], &["table", "gone.json", "peaks"], &["folder", "gone"]] {
        let (code, out, err) = p.run(&[args, &["--json"]].concat());
        assert!(code == 1 && serde_json::from_str::<Value>(&out).is_ok_and(|v| v["error"].is_string()) && !err.is_empty(), "{args:?}: {code} {out} {err}");
    }
}

#[test]
fn completions_know_every_command_and_option() {
    let p = Place::new("complete");
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let (code, out, _) = p.run(&["completions", shell]);
        assert!(code == 0 && ["peaks", "watch", "min-height", "calibration"].iter().all(|w| out.contains(w)), "{shell}");
        // Where the shell is there, it has to take the script. On Windows "bash" can be a stand-in that only fails.
        let check = match shell { _ if cfg!(windows) => continue, "bash" | "zsh" => vec!["-n"], "fish" => vec!["--no-execute"], _ => continue };
        p.write("script", out);
        if let Ok(o) = Command::new(shell).args(check).arg(p.at("script")).output() {
            assert!(o.status.success(), "{shell}: {}", String::from_utf8_lossy(&o.stderr));
        }
    }
    assert_eq!(p.run(&["completions", "tcsh"]).0, 2);
}

#[test]
fn a_folder_is_watched_and_a_run_is_measured_once_it_stands_still() {
    let p = Place::new("watch");
    p.write("old.csv", trace(&[(3.0, 100.0)]));
    let mut c = Command::new(BIN).current_dir(&p.0).args(["watch", ".", "--csv"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (tell, hear) = std::sync::mpsc::channel();
    let out = c.stdout.take().unwrap();
    std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(|l| { let _ = tell.send(l); }));
    let next = |s: u64| hear.recv_timeout(Duration::from_secs(s));
    assert!(next(20).unwrap().starts_with("file,"));
    // The instrument writes the run in pieces.
    let whole = trace(&[(3.0, 500.0)]);
    let mut f = fs::File::create(p.0.join("new.csv")).unwrap();
    for part in whole.as_bytes().chunks(whole.len() / 6 + 1) {
        f.write_all(part).unwrap();
        f.flush().unwrap();
        std::thread::sleep(Duration::from_millis(400));
    }
    drop(f);
    let row = next(20).unwrap();
    let _ = c.kill();
    let _ = c.wait();
    let area: f64 = row.split(',').nth(10).unwrap().parse().unwrap();
    assert!(row.contains("new.csv") && (area - 500.0).abs() < 1.0, "the whole run, not a part of it: {row}");
}

// The agent -------------------------------------------------------------

#[test]
fn what_no_check_looks_at_is_said() {
    let p = Place::new("other");
    assay(&p, "data");
    let r = p.ask(&[("process_sequence", json!({ "folder": "data", "project": { "method": method() } }))]);
    let v = &r[0]["structuredContent"];
    // Named by nobody, in one lot: 100 of 2600 of the area.
    let o = &v["other_peaks"];
    assert_eq!(o["columns"], json!(["at_min", "runs", "largest_area_percent", "in_run", "also_in_blank"]));
    assert_eq!(o["rows"].as_array().unwrap().len(), 1, "{o}");
    let row = &o["rows"][0];
    assert!((row[0].as_f64().unwrap() - 7.0).abs() < 0.01 && row[1] == "8" && (row[2].as_f64().unwrap() - 100.0 / 26.0).abs() < 0.05 && row[4] == false, "{row}");
    assert!(p.run(&["demo"]).1.contains("Other peaks. Outside every window of the method. No check looks at them."));
}

#[test]
fn a_folder_is_enough_for_a_sequence() {
    let p = Place::new("guess");
    assay(&p, "data");
    let r = p.ask(&[
        ("process_sequence", json!({ "folder": "data", "project": { "method": method() } })), ("process_sequence", json!({ "project": { "method": method() } })),
        ("save_project", json!({ "folder": "data", "project": { "method": method() }, "save_as": p.at("s.isocratic") })), ("process_sequence", json!({ "project_file": p.at("s.isocratic") })),
    ]);
    let v = &r[0]["structuredContent"];
    assert_eq!(v["amounts"], "amount in µg/mL", "{v}");
    // 20, 25 and 30 went in.
    for (n, want) in [(6, 20.0), (7, 25.0), (8, 30.0)] {
        for k in [3, 4] { assert!((v["rows"][n][k].as_f64().unwrap() / want - 1.0).abs() < 0.01, "{}", v["rows"][n]) }
    }
    // It says that these are guesses, and which.
    let g = &v["runs_from_names"];
    assert!(g["note"].as_str().unwrap().contains("guesses") && g["standards"].as_str().unwrap().starts_with("02_STD1_5ugmL.csv = 5") && g["blanks"] == "01_Blank.csv" && g["checks"] == "06_QC1_25ugmL.csv = 25.0", "{g}");
    assert!(r[1]["isError"] == true && r[1]["content"][0]["text"].as_str().unwrap().contains("or folder"), "{}", r[1]);
    // The folder by itself is a beginning: how many peaks each run has.
    let bare = &p.ask(&[("process_sequence", json!({ "folder": "data" }))])[0]["structuredContent"];
    assert!(bare["rows"].as_array().unwrap().len() == 9 && bare["rows"][7][3] == 3 && bare["note"].as_str().unwrap().contains("method.compounds"), "{bare}");
    assert_eq!(r[2]["structuredContent"]["runs"], 9);
    assert_eq!(r[3]["structuredContent"]["rows"], v["rows"], "saved once, it need not be sent again");
    // Amounts in two units cannot share a curve.
    p.write("mixed/std 5 ppm.csv", trace(&[(3.0, 100.0)]));
    p.write("mixed/std 5 ugmL.csv", trace(&[(3.0, 100.0)]));
    let r = p.ask(&[("process_sequence", json!({ "folder": "mixed", "project": { "method": method() } }))]);
    assert!(r[0]["isError"] == true && r[0]["content"][0]["text"].as_str().unwrap().contains("different units"));
    // A standard whose name states no amount gets none, and the answer says what to do about it.
    assert!(g["no_amount"].is_null());
    for name in ["std-1", "std-10", "check-10"] { p.write(&format!("bare/{name}.csv"), trace(&[(3.0, 100.0)])) }
    let r = p.ask(&[("process_sequence", json!({ "folder": "bare", "project": { "method": method() } }))]);
    let said = r[0]["structuredContent"]["runs_from_names"]["no_amount"].as_str().unwrap_or("");
    assert!(said.starts_with("3 of the standards and checks state no amount") && said.contains("project.runs"), "{}", r[0]);
}

#[test]
fn a_standard_that_fails_leads_to_the_tool_that_knows_why() {
    let p = Place::new("label");
    assay(&p, "data");
    // It says 50 and holds 39.
    p.write("data/05_STD4_50ugmL.csv", trace(&[(3.0, 40.0 * 39.0), (5.0, 60.0 * 39.0)]));
    p.write("data/051_STD5_100ugmL.csv", trace(&[(3.0, 4000.0), (5.0, 6000.0)]));
    let r = p.ask(&[("process_sequence", json!({ "folder": "data", "project": { "method": method() } })), ("explain_result", json!({ "folder": "data", "project": { "method": method() }, "run": "07_Lot A.csv", "compound": "A" }))]);
    let next = r[0]["structuredContent"]["next"][0].as_str().unwrap();
    assert!(next.starts_with("explain_result with run "), "{next}");
    let label = &r[1]["structuredContent"]["label"];
    assert!((label["implied"][0].as_f64().unwrap() - 39.0).abs() < 0.1, "{label}");
}

#[test]
fn short_answers_stay_short() {
    let p = Place::new("short");
    let r = p.ask(&[("explain_result", json!({ "project_file": "demo", "run": 9, "compound": "Caffeine" })), ("explain_result", json!({ "project_file": "demo" })), ("find_peaks", json!({ "file": "x".repeat(200_000) })), ("try_changes", json!({ "project_file": "demo", "changes": [{ "setting": "weight", "value": "none" }] }))]);
    let size = |r: &Value| r["content"][0]["text"].as_str().unwrap().len();
    // An area beside an amount says that it is one, here as in the full answer.
    let v = p.json(&["explain", "demo", "--run", "9", "--compound", "Caffeine", "--json"]);
    let s = &r[0]["structuredContent"];
    assert_eq!(s["steadiness"]["of"].as_str().or(s["of"].as_str()), v["steadiness"]["of"].as_str());
    assert!(r[1]["structuredContent"]["failed_checks"].as_str().unwrap().starts_with("1 check of this"));
    // Three thousand compounds are more than anyone reads.
    let many = json!({ "compounds": (0..3000).map(|i| json!({ "name": format!("c{i}"), "retention_min": 5 })).collect::<Vec<_>>() });
    let much = p.ask(&[("process_sequence", json!({ "project": { "method": many, "runs": [{ "file": format!("{FILES}agilent_hplc.cdf") }] } })), ("find_peaks", json!({ "file": "" }))]);
    assert!(much[0]["isError"] == true && size(&much[0]) < 300 && !much[1]["content"][0]["text"].as_str().unwrap().contains("Did you mean"), "{much:?}");
    // Before, these were 5600, 28000 and 200000 characters.
    assert!(size(&r[0]) < 3500, "{} {}", size(&r[0]), r[0]);
    assert!(size(&r[1]) < 9000, "{}", size(&r[1]));
    assert!(r[2]["isError"] == true && size(&r[2]) < 2300, "{}", size(&r[2]));
    // Another curve moves amounts and no areas, so there are none in the answer.
    let columns = r[3]["structuredContent"]["amounts"]["columns"].as_array().unwrap();
    assert!(!columns.iter().any(|c| c.as_str().unwrap().starts_with("area")), "{columns:?}");
}

#[test]
fn a_blank_shows_nobody_what_is_usual() {
    let p = Place::new("roles");
    for i in 1..=12 { p.write(&format!("data/Lot {i}.csv"), trace(&[(3.0, 800.0 + i as f64), (5.0, 1500.0)])) }
    p.write("data/Blank 1.csv", trace(&[]));
    p.write("data/STD 5ugmL.csv", trace(&[(3.0, 200.0), (5.0, 300.0)]));
    let r = p.ask(&[("compare_runs", json!({ "files": ["data"] }))]);
    let v = &r[0]["structuredContent"];
    assert_eq!((v["reference_runs"].as_u64(), v["not_judged"].as_str()), (Some(12), Some("1 blank and 1 standard, as their names or files say")), "{v}");
    assert!(v["differ"].as_array().unwrap().is_empty(), "{v}");
    // Drift is seen from run to run, so lot 10 must not come before lot 2.
    let all = p.json(&["together", "data", "--json"]);
    let names: Vec<&str> = all["runs"].as_array().unwrap().iter().map(|r| r["file"].as_str().unwrap()).filter(|n| n.starts_with("Lot")).collect();
    assert_eq!(names, (1..=12).map(|i| format!("Lot {i}.csv")).collect::<Vec<_>>());
}

/// The width around a wavelength was once taken for the width of a peak as well, 4 nm for 4 min,
/// and no peak was found.
#[test]
fn a_band_of_wavelengths_is_not_the_width_of_a_peak() {
    let p = Place::new("band");
    let file = format!("{FILES}spectra.uv");
    let at = |w: &[&str]| p.json(&[&["spectra", &file, "--nm", "280", "--json"], w].concat())["peaks"].clone();
    assert_eq!(at(&[]).as_array().unwrap().len(), 3);
    assert_eq!(at(&["--width", "4"]), at(&[]), "4 nm is what it takes when nothing is said");
    assert_eq!(at(&["--width", "10"]).as_array().unwrap().len(), 3);
}

/// Sends lines, and gives what comes back in time.
fn talk(p: &Place, lines: &[Value], pause: Duration) -> Vec<Value> {
    let mut c = Command::new(BIN).current_dir(&p.0).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    for l in lines { writeln!(i, "{l}").unwrap(); i.flush().unwrap(); std::thread::sleep(pause); }
    drop(i);
    String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn a_call_can_be_called_off_and_tells_how_far_it_is() {
    let p = Place::new("cancel");
    let whole = trace(&[(2.0, 500.0), (3.0, 500.0), (5.0, 300.0)]);
    for i in 0..600 { p.write(&format!("data/{i}.csv"), &whole) }
    let call = |id: u32, name: &str, a: Value| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": a, "_meta": { "progressToken": format!("t{id}") } } });
    let long = || json!({ "folder": "data", "most": 500 });
    let off = |id: u32| json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": id, "reason": "enough" } });
    // The first runs when it is called off, the second still waits, the third is wanted. Calling off
    // something unknown changes nothing.
    let start = Instant::now();
    let r = talk(&p, &[call(1, "read_folder", long()), call(2, "read_folder", long()), off(1), off(2), off(77), json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" })], Duration::ZERO);
    let quick = start.elapsed();
    let answered: Vec<&Value> = r.iter().filter(|m| !m["id"].is_null()).map(|m| &m["id"]).collect();
    assert_eq!(answered, [&json!(3)], "no word to a call that was called off");
    let start = Instant::now();
    let r = talk(&p, &[call(1, "read_folder", long()), call(2, "compare_runs", json!({ "files": ["data"] }))], Duration::ZERO);
    assert!(quick < start.elapsed(), "stopped in the middle, not at the end");
    // How far it is, only rising and never after the answer.
    for id in [1, 2] {
        let end = r.iter().position(|m| m["id"] == id).unwrap();
        let steps: Vec<(usize, f64)> = r.iter().enumerate().filter(|(_, m)| m["method"] == "notifications/progress" && m["params"]["progressToken"] == format!("t{id}")).map(|(k, m)| (k, m["params"]["progress"].as_f64().unwrap())).collect();
        assert!(steps.iter().all(|s| s.0 < end) && steps.windows(2).all(|w| w[0].1 < w[1].1), "{steps:?}");
    }
}

#[test]
fn two_servers_never_write_over_each_other() {
    let p = Place::new("two");
    let ask = |n: usize| json!({ "jsonrpc": "2.0", "id": n, "method": "tools/call", "params": { "name": "save_project", "arguments": { "project_file": "demo", "save_as": "same.isocratic" } } });
    let all: Vec<Vec<Value>> = std::thread::scope(|s| { let t: Vec<_> = (0..4).map(|n| { let (p, ask) = (&p, &ask); s.spawn(move || talk(p, &[ask(n)], Duration::ZERO)) }).collect(); t.into_iter().map(|t| t.join().unwrap()).collect() });
    assert_eq!(all.iter().filter(|r| r[0]["result"]["isError"] == false).count(), 1, "{all:?}");
    assert_eq!(p.run(&["verify", "same.isocratic"]).0, 0);
}

/// Names in Chinese were rows of empty boxes in every picture.
#[test]
fn a_chinese_name_is_never_an_empty_box() {
    let p = Place::new("writing");
    p.write("咖啡.csv", trace(&[(4.0, 60.0)]));
    p.write("project.json", json!({ "method": { "compounds": [{ "name": "咖啡因", "retention_min": 4.0 }] }, "runs": [{ "file": "咖啡.csv", "sample": "咖啡样品 3" }] }).to_string());
    // An SVG holds the letters themselves.
    let v = p.json(&["look", "project.json", "a.svg", "--json"]);
    let svg = fs::read_to_string(p.at("a.svg")).unwrap();
    assert!(svg.contains(">咖啡样品 3</text>") && svg.contains(">1 咖啡因</text>") && v["not_drawn"].is_null(), "{v}");
    // A PNG says what stands there, and where to see it. The numbers keep the true name.
    let (code, out, err) = p.run(&["look", "project.json"]);
    assert!(code == 0 && out.contains("Saved as .svg it shows them") && out.contains("咖啡因"), "{out}{err}");
    let r = &p.ask(&[("look", json!({ "project_file": "project.json" }))])[0]["structuredContent"];
    assert!(r["not_drawn"].as_str().unwrap().contains(".svg") && r["sample"] == "咖啡样品 3" && r["rows"][0][1] == "咖啡因", "{r}");
    // Polish, Greek and Russian have shapes, so nothing is said about them.
    p.write("Łódź Кофе Καφές.csv", trace(&[(4.0, 60.0)]));
    let v = p.json(&["look", "Łódź Кофе Καφές.csv", "--json"]);
    assert!(v["not_drawn"].is_null() && v["saved"] == "Łódź Кофе Καφές.png", "{v}");
}

/// What a dip is, the engine decides. Here only: the word reaches it from every command that
/// measures. An engine that does not know it says so, and nothing is measured without it in silence.
#[test]
fn dips_are_counted_when_asked_for() {
    let p = Place::new("dips");
    p.write("ri.csv", trace(&[(3.0, 60.0), (6.0, -60.0)]));
    for args in [&["peaks", "ri.csv", "--dips", "--json"][..], &["export", "ri.csv", "ri.xlsx", "--dips", "--json"], &["compare", "ri.csv", "--dips", "--json"]] {
        let v = p.json(args);
        match v["error"].as_str() {
            Some(e) => assert!(e.contains("dips") || args[0] == "compare", "{args:?}: {e}"),
            None if args[0] == "peaks" => {
                let near = |v: &Value| v["peaks"].as_array().unwrap().iter().any(|q| (q["retention_min"].as_f64().unwrap() - 6.0).abs() < 0.05);
                assert!(near(&v) && !near(&p.json(&["peaks", "ri.csv", "--json"])), "{v}");
            }
            None => {}
        }
    }
}

/// The disk is full halfway through. Half a result looks like a result, so nothing stays behind.
#[cfg(unix)]
#[test]
fn a_file_that_does_not_fit_leaves_nothing_behind() {
    let p = Place::new("half");
    for (args, name) in [("export demo x.xlsx", "x.xlsx"), ("look demo --run 9 x.png", "x.png"), ("table demo peaks x.csv", "x.csv")] {
        // Files may grow to one or two thousand bytes here. Without its signal the write itself fails.
        let (code, out, err) = told(Command::new("sh").current_dir(&p.0).args(["-c", &format!("trap '' XFSZ; ulimit -f 2; exec \"{BIN}\" {args}")]).output().unwrap());
        assert!(code == 1 && err.contains(name) && !p.0.join(name).exists(), "{args}: {code} {out}{err}");
    }
}

fn pipe(p: &Place, args: &[&str], input: &Value) -> (i32, Value) {
    let mut c = Command::new(BIN).args(args).current_dir(&p.0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    writeln!(c.stdin.take().unwrap(), "{input}").unwrap();
    let (code, out, err) = told(c.wait_with_output().unwrap());
    (code, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{args:?}: {e}: {out} {err}")))
}

#[test]
fn pipelines_keep_units_failures_and_points() {
    let p = Place::new("pipes");
    p.write("peak.csv", trace(&[(3.0, 100.0)]));
    let project = json!({"method":{"compounds":[{"name":"X","retention_min":3}],"calibration":{"unit":"mg/L"},"limits":{"min_plates":999999}}, "runs":[{"file":"peak.csv","role":"standard","amount":1}]});
    let (code, full) = pipe(&p, &["process", "-", "--json"], &project);
    assert_eq!(code, 3, "{full}");
    assert_eq!(full["amount_unit"], "mg/L");
    let (code, short) = pipe(&p, &["process", "-", "--summary"], &project);
    assert_eq!(code, 3);
    assert!(short["failed_checks"].as_array().unwrap().iter().any(|x| x["check"] == "Plates"), "{short}");
    assert!(short["amounts"].as_str().unwrap().contains("mg/L"));
    assert!(p.run(&["demo", "--summary"]).1.len() < 8000);
    let t = p.json(&["trace", "peak.csv", "--from", "2", "--to", "4", "--points", "40", "--json"]);
    assert!(t["points"].as_array().unwrap().iter().any(|xy| xy[1].as_f64().unwrap() > 18.0));
    assert!(t["points"].as_array().unwrap().len() <= 42);
    for args in [&["trace", "peak.csv", "--points", "9", "--json"][..], &["read", "bad", "--width", "1", "--json"], &["peaks", "peak.csv", "--json", "--csv"]] {
        assert_eq!(p.run(args).0, 2);
        assert!(p.json(args)["error"].is_string());
    }
    let r = p.ask(&[("process_sequence", json!({"project_file":"-"})), ("run_demo", json!({}))]);
    assert!(r[0]["isError"] == true && r[1]["isError"] == false);
}

#[test]
fn discover_preview_and_save_without_touching_the_original() {
    let p = Place::new("catalog");
    let catalog = p.json(&["schema"]);
    for c in catalog["commands"].as_array().unwrap() {
        assert_eq!(p.json(&["schema", c["name"].as_str().unwrap()]), *c);
    }
    assert!(catalog["tools"].as_array().unwrap().iter().all(|t| !t.as_str().unwrap().contains("accept")));
    assert_eq!(p.json(&["schema", "tool:app_propose"])["inputSchema"]["required"], json!(["state","reason","changes"]));
    assert_eq!(p.run(&["call", "app_accept"]).0, 2);
    assert_eq!(p.run(&["save","demo","old.isocratic"]).0, 0);
    let bytes = fs::read(p.at("old.isocratic")).unwrap();
    let changes = json!([{"run":9,"edit":{"kind":"set","start_min":8.2,"end_min":8.7}}]);
    let (code, trial) = pipe(&p, &["try","old.isocratic","-"], &changes);
    assert_eq!(code, 0, "{trial}");
    assert_eq!(trial["amount_unit"], "mg/L");
    assert_eq!(trial["saved"], false);
    let args = json!({"project_file":"old.isocratic","changes":changes});
    assert_eq!(pipe(&p, &["call","try_changes","-"], &args).1, trial);
    assert_eq!(p.ask(&[("try_changes",args)])[0]["structuredContent"], trial);
    let result = pipe(&p, &["save","-o","new.isocratic","old.isocratic","--changes","-","--json"], &changes);
    assert_eq!(result.0, 0, "{result:?}");
    assert_eq!(fs::read(p.at("old.isocratic")).unwrap(), bytes);
    assert!(p.json(&["verify","new.isocratic","--json"])["intact"] == true);
    let a = p.ask(&[
        ("read_project", json!({"project_file":"new.isocratic","section":"runs","start":9,"most":1})),
        ("read_project", json!({"project_file":"new.isocratic","section":"trail"})),
        ("export_table", json!({"project_file":"new.isocratic","what":"amounts","most":1})),
        ("read_project", json!({"project_file":"new.isocratic"})),
    ]);
    let run = &a[0]["structuredContent"]["runs"][0];
    assert!(run["data"].is_null() && run["edits"][0]["kind"] == "set", "{run}");
    assert_eq!(a[0]["structuredContent"]["next"], 10);
    assert!(a[1]["structuredContent"]["trail"].as_array().unwrap().iter().any(|e| e["entry"]["action"] == "Change"));
    assert_eq!(a[2]["structuredContent"]["next"], 2);
    assert_eq!(a[3]["structuredContent"]["method"]["calibration"]["unit"], "mg/L");
    assert_eq!(pipe(&p, &["save","demo","bad.isocratic","--changes","-","--json"], &json!({})).0, 1);
    assert!(!p.0.join("bad.isocratic").exists());
}

#[test]
fn report_uses_the_same_measurements_and_never_interprets_sample_names() {
    let p = Place::new("paper");
    p.write("peak.csv", trace(&[(3.0, 100.0)]));
    let project = json!({"method":{"compounds":[{"name":"A&B","retention_min":3}],"calibration":{"unit":"mg/L"},"limits":{"min_plates":999999}}, "runs":[{"file":"peak.csv","sample":"</td><script>1</script>","role":"standard","amount":1}]});
    p.write("p.json", project.to_string());
    let (code, html, err) = p.run(&["report","p.json"]);
    assert_eq!(code, 0, "{err}");
    for t in ["A&amp;B","&lt;script&gt;","mg/L","Plates","checks failed","data:image/svg+xml;base64,","System suitability","100"] {
        assert!(html.contains(t), "{t}");
    }
    assert!(!html.contains("<script>"));
    let args = json!({"project_file":"p.json","save_as":"new.html"});
    let r = p.ask(&[("export_report",args.clone()),("export_report",args)]);
    assert_eq!(r[0]["structuredContent"]["saved"], "new.html", "{r:?}");
    assert_eq!(r[1]["isError"], true);
    assert_eq!(fs::read_to_string(p.at("new.html")).unwrap(), html);
    assert_eq!(p.run(&["report","p.json","new.html"]).0, 1);
    assert!(!p.run(&["report","p.json","--no-charts"]).1.contains("data:image/"));
}

#[test]
fn comparisons_use_the_runs_in_a_saved_project() {
    let p = Place::new("compare-project");
    for n in 1..=3 {
        p.write(&format!("r{n}.csv"), trace(&[(3.0, 100.0 * n as f64),(5.0, 230.0),(7.0, 120.0)]));
    }
    p.write("p.json", json!({"runs":[{"file":"r1.csv","reference":true},{"file":"r2.csv"},{"file":"r3.csv","sample":"Last"}]}).to_string());
    assert_eq!(p.run(&["save","p.json","batch.isocratic"]).0, 0);
    for n in 1..=3 { fs::remove_file(p.at(&format!("r{n}.csv"))).unwrap(); }
    let two = p.json(&["diff","batch.isocratic","--runs","1,3","--json"]);
    assert_eq!(two["run"]["name"], "Last", "{two}");
    assert_eq!(two["differ"], 1);
    let many = p.json(&["together","batch.isocratic","--summary"]);
    assert_eq!(many["reference_runs"], 1, "{many}");
    let r = p.ask(&[("compare_two_runs",json!({"project_file":"batch.isocratic","pair":[1,3]})),
                    ("compare_runs",json!({"project_file":"batch.isocratic"})),
                    ("compare_two_runs",json!({"project_file":"batch.isocratic","pair":[1,1]}))]);
    assert_eq!(r[0]["structuredContent"]["differ"], 1, "{r:?}");
    assert_eq!(r[1]["structuredContent"], many);
    assert_eq!(r[2]["isError"], true);
}

#[test]
fn the_download_includes_a_working_skill() {
    let p = Place::new("skill");
    let (code, guide, _) = p.run(&["help", "skill"]);
    assert_eq!(code, 0);
    assert!(guide.starts_with("---\nname: isocratic\n"));
    assert_eq!(p.run(&["help", "agents"]).1, guide, "an agent that guesses the word finds the same page");
    let commands = guide.split("```sh\n").nth(1).unwrap().split("```").next().unwrap();
    for line in commands.lines() {
        let args = line.strip_prefix("isocratic ").unwrap().split_whitespace().collect::<Vec<_>>();
        let (code, _, err) = p.run(&args);
        assert_eq!(code, 0, "{line} {err}");
    }
    assert!(fs::read_to_string(p.at("review.html")).unwrap().contains("Caffeine"));
    assert!(fs::read_to_string(p.at("amounts.csv")).unwrap().contains("mg/L"));
    p.write("a.csv", trace(&[(3.0, 500.0)]));
    assert_eq!(p.json(&["peaks", "a.csv", "--summary"])["rows"][0][1], 3);
    assert_eq!(p.run(&["diff", "a.csv", "a.csv", "--demo"]).0, 2);
    assert!(p.json(&["diff", "--summary"])["peaks"]["rows"].is_array());
}

/// The chromatogram in an mzML file is a run like any other, on the command line and for an agent.
#[test]
fn an_mzml_file_is_a_run_like_any_other() {
    let p = Place::new("mzml");
    let letters: Vec<char> = ('A'..='Z').chain('a'..='z').chain('0'..='9').chain(['+', '/']).collect();
    let packed = |v: &[f64]| -> String {
        let bytes: Vec<u8> = v.iter().flat_map(|v| v.to_le_bytes()).collect();
        bytes.chunks(3).map(|c| {
            let n = c.iter().fold(0u32, |n, v| n << 8 | *v as u32) << (8 * (3 - c.len()));
            (0..4).map(|i| if i > c.len() { '=' } else { letters[(n >> (18 - 6 * i)) as usize & 63] }).collect::<String>()
        }).collect()
    };
    let array = |v: &[f64], what: &str| format!("<binaryDataArray><cvParam accession=\"MS:1000523\"/><cvParam accession=\"MS:1000576\"/><cvParam {what}/><binary>{}</binary></binaryDataArray>", packed(v));
    let (t, y): (Vec<f64>, Vec<f64>) = (0..600).map(|i| i as f64 / 100.0).map(|t| (t, 1.0 + 400.0 * (-0.5 * ((t - 3.0) / 0.06).powi(2)).exp())).unzip();
    p.write("run.mzML", format!("<?xml version=\"1.0\"?><mzML><run id=\"r\"><chromatogramList count=\"1\"><chromatogram index=\"0\" id=\"TIC\" defaultArrayLength=\"600\"><cvParam accession=\"MS:1000235\"/><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></chromatogram></chromatogramList></run></mzML>",
        array(&t, "accession=\"MS:1000595\" unitAccession=\"UO:0000031\""), array(&y, "accession=\"MS:1000515\" unitName=\"number of detector counts\"")));
    let v = p.json(&["read", "run.mzML", "--json"]);
    assert_eq!((v["format"].as_str(), v["signals"][0]["units"].as_str(), v["signals"][0]["points"].as_u64()), (Some("mzML"), Some("counts"), Some(600)), "{v}");
    let short = p.json(&["peaks", "run.mzML", "--summary"]);
    assert_eq!((short["rows"][0][1].as_f64(), short["area_unit"].as_str(), short["measured_in"].as_str()), (Some(3.0), Some("counts x s"), Some("min")), "{short}");
    let r = p.ask(&[("read_run", json!({ "file": "run.mzML" })), ("find_peaks", json!({ "file": "run.mzML" })), ("read_folder", json!({ "folder": "." }))]);
    assert_eq!(r[0]["structuredContent"]["format"], "mzML", "{}", r[0]);
    assert_eq!(r[1]["structuredContent"]["rows"], short["rows"]);
    assert_eq!(r[2]["structuredContent"]["rows"][0][0], "run.mzML", "{}", r[2]);
}

/// Whatever a program asks for with --json or --summary, standard output holds JSON and nothing
/// else, the error stands on standard error with what to do next, and the exit code says which.
#[test]
fn a_program_always_gets_json_and_a_next_step() {
    let p = Place::new("json");
    assay(&p, "data");
    p.write("data/p.json", json!({ "method": method(), "runs": [{ "file": "02_STD1_5ugmL.csv", "role": "standard", "amount": 5 }, { "file": "05_STD4_50ugmL.csv", "role": "standard", "amount": 50 }, { "file": "08_Lot B.csv" }] }).to_string());
    p.write("changes.json", json!([{ "run": 3, "edit": { "kind": "remove", "start_min": 6.5, "end_min": 7.5 } }]).to_string());
    let instrument = format!("{FILES}agilent_hplc.cdf");
    // One value, or one on each line where there is a line for each run.
    let lines = |out: &str| serde_json::from_str::<Value>(out).map(|v| vec![v]).unwrap_or_else(|_| out.lines().map(|l| serde_json::from_str::<Value>(l).unwrap_or_else(|e| panic!("{e}: {l}"))).collect());
    // Each with the exit code it must end on.
    for (args, code) in [
        (vec!["--json"], 0), (vec!["help", "--json"], 0), (vec!["help", "peaks", "--json"], 0), (vec!["help", "scripts", "--json"], 0), (vec!["help", "files", "--json"], 0), (vec!["help", "skill", "--json"], 0), (vec!["help", "project", "--json"], 0), (vec!["help", "plan", "--json"], 0), (vec!["version", "--json"], 0), (vec!["schema"], 0), (vec!["schema", "tool:look"], 0),
        (vec!["read", "data/08_Lot B.csv", "--json"], 0), (vec!["folder", "data", "--json"], 0), (vec!["data", "--json"], 0), (vec!["peaks", "data", "--summary"], 0), (vec!["peaks", "data", "gone.csv", "--json"], 1), (vec!["data/08_Lot B.csv", "--summary"], 0),
        (vec!["trace", "data/08_Lot B.csv", "--json"], 0), (vec!["look", "data/08_Lot B.csv", "--peak", "3", "three.png", "--json"], 0), (vec!["look", "data/08_Lot B.csv", "three.png", "--json"], 1), (vec!["compare", &instrument, "--summary"], 0), (vec!["compare", "data/08_Lot B.csv", "--json"], 1),
        (vec!["process", "data/p.json", "--summary"], 3), (vec!["process", "data/p.json", "--json"], 3), (vec!["process", "data/p.json", "--run", "3", "--summary"], 3), (vec!["process", "data/p.json", "--run", "9", "--summary"], 1), (vec!["explain", "data/p.json", "--summary"], 0), (vec!["explain", "data/p.json", "--run", "3", "--compound", "A", "--summary"], 0),
        (vec!["try", "data/p.json", "changes.json"], 0), (vec!["try", "data/p.json", "gone.json"], 1), (vec!["try", "data/p.json"], 2), (vec!["table", "data/p.json", "calibration", "--json"], 0), (vec!["table", "data/p.json", "sums", "--json"], 2),
        (vec!["diff", "data/07_Lot A.csv", "data/08_Lot B.csv", "--summary"], 0), (vec!["diff", "data/p.json", "--runs", "1,3", "--summary"], 0), (vec!["diff", "data/07_Lot A.csv", "--json"], 2), (vec!["together", "data", "--summary"], 0), (vec!["together", "--json"], 2),
        (vec!["report", "data/p.json", "r.html", "--json"], 0), (vec!["report", "data/p.json", "r.html", "--json"], 1), (vec!["report", "data/p.json", "--json"], 2), (vec!["save", "data/p.json", "s.isocratic", "--changes", "changes.json", "--json"], 0), (vec!["verify", "s.isocratic", "--json"], 0), (vec!["verify", "data/p.json", "--json"], 1),
        (vec!["export", "data/p.json", "out.xlsx", "--json"], 0), (vec!["plan", "demo", "--summary"], 0), (vec!["demo", "--summary"], 0), (vec!["call", "run_demo"], 0), (vec!["call", "read_run"], 1), (vec!["call", "nothing"], 2), (vec!["frobnicate", "--json"], 2), (vec!["peaks", "--nope", "--json"], 2), (vec!["mcp", "--json"], 2),
    ] {
        let (got, out, err) = p.run(&args);
        assert_eq!(got, code, "{args:?}: {out} {err}");
        let all = lines(&out);
        assert!(!all.is_empty(), "{args:?} printed nothing");
        // An error is said twice: as JSON for the program, in words for whoever reads the log.
        if code == 1 || code == 2 {
            assert!(all.iter().any(|v| v["error"].is_string()) && err.starts_with("isocratic: "), "{args:?}: {out} {err}");
        } else {
            assert!(all.iter().all(|v| v["error"].is_null()), "{args:?}: {out}");
        }
    }
    // The help for a program is the same table that schema prints.
    assert_eq!(p.json(&["help", "peaks", "--json"]), p.json(&["schema", "peaks"]));
    assert_eq!(p.json(&["--json"]), p.json(&["schema"]));
    assert_eq!(p.json(&["version", "--json"])["version"], env!("CARGO_PKG_VERSION"));
    assert!(p.json(&["help", "scripts", "--json"])["text"].as_str().unwrap().contains("Exit codes"));
    // What to do next.
    for (args, next) in [(vec!["frobnicate"], "isocratic help lists them all"), (vec!["call", "read_run"], "isocratic schema tool:read_run shows what it takes"), (vec!["call", "nothing"], "isocratic schema for the list"), (vec!["peaks", "--nope"], "isocratic help peaks says more"),
        (vec!["read", "data/08_Lot B"], "Did you mean \"08_Lot B.csv\"?"), (vec!["look", "data/08_Lot B.csv", "three.png"], "Choose another name"), (vec!["verify", "data/p.json"], "never saved by Isocratic"), (vec!["process", "data/p.json", "--run", "9"], "The sequence has 3")] {
        let err = p.run(&args).2;
        assert!(err.contains(next), "{args:?}: {err}");
    }
    // The short answers are those of the agent tools.
    let one = json!({ "project_file": "data/p.json", "run": 3, "compound": "A" });
    assert_eq!(p.json(&["explain", "data/p.json", "--run", "3", "--compound", "A", "--summary"]), pipe(&p, &["call", "explain_result", "-"], &one).1);
    assert_eq!(p.json(&["compare", &instrument, "--summary"]), pipe(&p, &["call", "compare_with_instrument", "-"], &json!({ "file": instrument })).1);
    // A picture is a file here, never a screen full of letters.
    let seen = pipe(&p, &["call", "look", "-"], &json!({ "file": "data/08_Lot B.csv" })).1;
    assert!(seen["picture"].as_str().unwrap().contains("save_as") && seen.to_string().len() < 2000, "{seen}");
}

/// A number without its unit is half a number. Short answers say what times, areas and amounts are in.
#[test]
fn short_answers_name_their_units() {
    let p = Place::new("units");
    assay(&p, "data");
    p.write("data/p.json", json!({ "method": { "compounds": method()["compounds"], "calibration": { "unit": "µg/mL" } }, "runs": [{ "file": "02_STD1_5ugmL.csv", "role": "standard", "amount": 5 }, { "file": "05_STD4_50ugmL.csv", "role": "standard", "amount": 50 }, { "file": "08_Lot B.csv" }] }).to_string());
    p.write("changes.json", json!([{ "run": 3, "edit": { "kind": "remove", "start_min": 6.5, "end_min": 7.5 } }]).to_string());
    let peaks = p.json(&["peaks", "data/08_Lot B.csv", "--summary"]);
    assert_eq!((&peaks["measured_in"], &peaks["area_unit"], &peaks["units"]), (&json!("min"), &json!("mAU x s"), &json!("mAU")));
    let seen = p.json(&["look", "data/08_Lot B.csv", "--json", "seen.png"]);
    assert_eq!((&seen["measured_in"], &seen["area_unit"], &seen["units"]), (&json!("min"), &json!("mAU x s"), &json!("mAU")), "{seen}");
    let two = p.json(&["diff", "data/07_Lot A.csv", "data/08_Lot B.csv", "--summary"]);
    assert_eq!((&two["measured_in"], &two["reference"]["area_unit"], &two["run"]["area_unit"]), (&json!("min"), &json!("mAU x s"), &json!("mAU x s")), "{two}");
    let tried = p.json(&["try", "data/p.json", "changes.json"]);
    assert_eq!((&tried["measured_in"], &tried["area_unit"], &tried["amount_unit"]), (&json!("min"), &json!("mAU x s"), &json!("µg/mL")), "{tried}");
    assert_eq!(tried["unnamed_peaks"]["rows"][0][3], "gone");
    let curve = p.json(&["table", "data/p.json", "calibration", "--json"]);
    assert_eq!((&curve["response"], &curve["amount_unit"]), (&json!("area in mAU x s"), &json!("µg/mL")));
    let short = p.json(&["process", "data/p.json", "--summary"]);
    assert_eq!((&short["measured_in"], &short["area_unit"], &short["amount_unit"]), (&json!("min"), &json!("mAU x s"), &json!("µg/mL")));
    let page = p.ask(&[("export_table", json!({ "project_file": "data/p.json", "what": "calibration" })), ("export_table", json!({ "project_file": "data/p.json", "what": "peaks" }))]);
    assert_eq!(page[0]["structuredContent"]["response"], "area in mAU x s");
    assert!(page[1]["structuredContent"]["response"].is_null() && page[1]["structuredContent"]["columns"].to_string().contains("Area (mAU x s)"));
    // Volumes in place of times change the names of the fields and the unit of the areas with them.
    let ml = p.json(&["diff", &format!("{FILES}unicorn.zip"), &format!("{FILES}unicorn.zip"), "--injections", "1,1", "--summary"]);
    assert!(ml["error"].is_string(), "the same run twice is refused: {ml}");
    let volume = p.json(&["look", &format!("{FILES}unicorn.zip"), "--json", "ml.png"]);
    assert_eq!((&volume["measured_in"], &volume["area_unit"]), (&json!("ml"), &json!("mAU x ml")), "{volume}");
}
