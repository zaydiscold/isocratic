//! `isocratic export`, the tool of the same name, and what a file says about its own dilution.
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf, process::{Command, Stdio}};

fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

/// A folder of its own that goes away again.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("isocratic-{name}-{}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn at(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
    fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn csv(area: f64, head: &str) -> String {
    let t: String = (0..2000).map(|i| { let t = i as f64 * 0.005; format!("{t:.3}\t{:.9}\n", area / 7.519884823893 * (-0.5 * ((t - 5.0) / 0.05f64).powi(2)).exp()) }).collect();
    format!("{head}Time (min)\tSignal (mAU)\n{t}")
}

fn project(f: &Folder) -> String {
    for (n, a) in [("s1", 100.0), ("s2", 200.0), ("s3", 400.0)] {
        fs::write(f.at(&format!("{n}.txt")), csv(a, "")).unwrap();
    }
    fs::write(f.at("u.txt"), csv(200.0, "Sample Name\ttea\nDilution Factor\t10\n")).unwrap();
    let p = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 5.0 }] }, "runs": [{ "file": "s1.txt", "role": "standard", "amount": 1 }, { "file": "s2.txt", "role": "standard", "amount": 2 }, { "file": "s3.txt", "role": "standard", "amount": 4 }, { "file": "u.txt" }] });
    fs::write(f.at("p.json"), p.to_string()).unwrap();
    f.at("p.json")
}

#[test]
fn a_file_never_goes_over_another() {
    let f = Folder::new("export");
    let p = project(&f);
    for end in ["xlsx", "csv", "cdf"] {
        let to = f.at(&format!("out.{end}"));
        assert_eq!(run(&["export", &p, &to]).0, 0);
        let (code, _, said) = run(&["export", &p, &to]);
        assert!(code == 1 && said.contains("already exists"), "{said}");
    }
    let made: Vec<String> = f.names().into_iter().filter(|n| n.starts_with("out")).collect();
    assert_eq!(made, ["out-1-s1.cdf", "out-2-s2.cdf", "out-3-s3.cdf", "out-4-u.cdf", "out.csv", "out.xlsx"]);
    // One name taken among several: none is written.
    for n in ["out-1-s1.cdf", "out-2-s2.cdf", "out-4-u.cdf"] {
        fs::remove_file(f.at(n)).unwrap();
    }
    assert_eq!(run(&["export", &p, &f.at("out.cdf")]).0, 1);
    assert_eq!(f.names().iter().filter(|n| n.ends_with(".cdf")).count(), 1);
    assert_eq!(run(&["export", &p, &f.at("out.pdf")]).0, 1);
    assert_eq!(run(&["export", &p]).0, 2);
}

#[test]
fn one_run_goes_out_and_comes_back() {
    let f = Folder::new("one");
    project(&f);
    let (code, _, e) = run(&["export", &f.at("u.txt"), &f.at("u.cdf")]);
    assert_eq!(code, 0, "{e}");
    let v: Value = serde_json::from_str(&run(&["compare", &f.at("u.cdf"), "--json"]).1).unwrap();
    assert!(v["signals"][0]["rows"][0]["on_their_baseline_percent"].as_f64().unwrap().abs() < 1e-3, "{v}");
    assert_eq!(run(&["export", &f.at("p.json"), &f.at("p.csv"), "--width", "0.1"]).0, 1, "a project has its own settings");
}

#[test]
fn a_dilution_in_the_file_counts_and_is_kept() {
    let f = Folder::new("dilution");
    let p = project(&f);
    let out: Value = serde_json::from_str(&run(&["process", &p, "--json"]).1).unwrap();
    let amount = |v: &Value| v["runs"][3]["amounts"][0]["amount"].as_f64().unwrap();
    assert!((amount(&out) - 20.0).abs() < 1e-3, "{}", amount(&out));
    assert!(out["runs"][3]["notes"].to_string().contains("Diluted 10"), "{}", out["runs"][3]["notes"]);
    let saved = f.at("p.isocratic");
    assert_eq!(run(&["save", &p, &saved]).0, 0);
    let kept: Value = serde_json::from_slice(&fs::read(&saved).unwrap()).unwrap();
    assert_eq!(kept["runs"][3]["dilution"], 10.0);
    assert_eq!(run(&["verify", &saved]).0, 0);
    let again: Value = serde_json::from_str(&run(&["process", &saved, "--json"]).1).unwrap();
    assert!((amount(&again) - 20.0).abs() < 1e-3);
    // What the project says wins, and the difference is mentioned.
    fs::write(&p, fs::read_to_string(&p).unwrap().replace("{\"file\":\"u.txt\"}", "{\"file\":\"u.txt\",\"dilution\":1}")).unwrap();
    let out: Value = serde_json::from_str(&run(&["process", &p, "--json"]).1).unwrap();
    assert!((amount(&out) - 2.0).abs() < 1e-3);
    assert!(out["runs"][3]["notes"].to_string().contains("The file says"), "{}", out["runs"][3]["notes"]);
    // And so does the workbook made from the first one.
    let (_, _, e) = run(&["export", &saved, &f.at("p.csv")]);
    assert!(fs::read_to_string(f.at("p.csv")).unwrap().contains(",tea,unknown,"), "{e}");
}

#[test]
fn agents_can_export() {
    let f = Folder::new("tool");
    project(&f);
    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let ask = |a: Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "export_file", "arguments": a } });
    {
        let mut i = c.stdin.take().unwrap();
        writeln!(i, "{}", ask(json!({ "project_file": f.at("p.json"), "save_as": f.at("t.xlsx") }))).unwrap();
        writeln!(i, "{}", ask(json!({ "project_file": f.at("p.json"), "save_as": f.at("t.xlsx") }))).unwrap();
        writeln!(i, "{}", ask(json!({ "save_as": f.at("t2.xlsx") }))).unwrap();
    }
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    let r: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert!(r[0]["result"]["structuredContent"]["saved"][0].as_str().unwrap().ends_with("t.xlsx"), "{}", r[0]);
    assert_eq!((&r[1]["result"]["isError"], &r[2]["result"]["isError"]), (&json!(true), &json!(true)));
}
