use serde_json::{json, Value};
use std::{fs, io::Write, process::{Command, Stdio}};

fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap())
}

/// The same, with what went to the error stream.
fn both(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8([o.stdout, o.stderr].concat()).unwrap())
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
    assert_eq!(r[1]["result"]["tools"].as_array().unwrap().len(), 24);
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
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["runs"][0]["amounts"][0]["peak"], 1, "everything counts from 1 outside");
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

/// Asks the agent server one thing and gives back its reply.
fn ask(name: &str, arguments: Value) -> Value {
    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    writeln!(c.stdin.take().unwrap(), "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } })).unwrap();
    serde_json::from_slice::<Value>(&c.wait_with_output().unwrap().stdout).unwrap()["result"].clone()
}
const REAL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures/agilent_hplc.cdf");

#[test]
fn slips_are_refused_and_named() {
    let said = |name: &str, a: Value| { let r = ask(name, a); assert_eq!(r["isError"], true, "{r}"); r["content"][0]["text"].as_str().unwrap().to_string() };
    assert!(said("find_peaks", json!({ "file": REAL, "widht": 0.1 })).contains("no option \"widht\". Did you mean \"width\"? It takes: "));
    assert!(said("find_peaks", json!({})).contains("needs \"file\""));
    assert!(said("find_peaks", json!({ "file": REAL, "signal": "DAD1 B" })).contains("It has 0 (DAD1 A"));
    assert!(said("find_peaks", json!({ "file": REAL, "signal": 3 })).contains("has no signal 3"));
    assert!(said("find_peaks", json!({ "file": REAL, "from": 9, "to": 3 })).contains("ends before it starts"));
    assert!(said("process_sequence", json!({ "project": { "method": { "weigth": 1 }, "runs": [{ "file": REAL }] } })).contains("weigth"));
    assert_eq!(run(&["peaks", REAL, "--signal", "-1"]).0, 1);
    for wrong in [&["peaks", REAL, "--widht", "1"][..], &["peaks", REAL, "--width"], &["peaks", REAL, "--overlap", "both"], &["read", REAL, "--width", "0.1"], &["trace", REAL, "--width", "0.1"]] {
        assert_eq!(run(wrong).0, 2, "{wrong:?}");
    }
}

#[test]
fn a_signal_goes_by_number_or_name() {
    let by = |s: &str| run(&["peaks", REAL, "--signal", s, "--json"]);
    assert_eq!(by("0"), by("DAD1 A, Sig=254,4 Ref=360,100"));
    assert_eq!(by("0").0, 0);
}

#[test]
fn our_arithmetic_is_the_instruments_own() {
    let v: Value = serde_json::from_str(&run(&["compare", REAL, "--json"]).1).unwrap();
    let rows = v["signals"][0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 8);
    for r in rows {
        // On the baseline that Agilent's software drew, every area comes out as it printed it.
        assert!(r["on_their_baseline_percent"].as_f64().unwrap().abs() < 1e-4, "{r}");
        assert!(r["our_area"].is_number(), "{r}");
    }
}

#[test]
fn a_thinned_trace_keeps_its_peaks() {
    let r = ask("read_trace", json!({ "file": REAL, "points": 60 }))["structuredContent"].clone();
    let points = r["points"].as_array().unwrap();
    assert!((30..=62).contains(&points.len()), "{}", points.len());
    let top = points.iter().map(|p| p[1].as_f64().unwrap()).fold(f64::MIN, f64::max);
    let whole: Value = serde_json::from_str(&run(&["read", REAL, "--json"]).1).unwrap();
    assert_eq!(top, whole["signals"][0]["highest"].as_f64().unwrap());
}

#[test]
fn an_agent_can_hand_a_finished_project_to_a_person() {
    let dir = std::env::temp_dir().join(format!("isocratic-save-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for (name, top) in [("std1", 10.0), ("std2", 20.0), ("std3", 40.0), ("sample", 25.0)] {
        let csv: String = (0..2000).map(|i| { let t = i as f64 * 0.005; format!("{t:.3},{:.6}\n", 1.0 + top * (-0.5 * ((t - 5.0) / 0.08f64).powi(2)).exp()) }).collect();
        fs::write(dir.join(format!("{name}.csv")), format!("min,mAU\n{csv}")).unwrap();
    }
    let project = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 5.0 }], "calibration": { "unit": "mg/L" } }, "runs": [
        { "file": "std1.csv", "role": "standard", "amount": 1 }, { "file": "std2.csv", "role": "standard", "amounts": { "A": 2 } }, { "file": "std3.csv", "role": "standard", "amount": 4 }, { "file": "sample.csv", "role": "unknown", "dilution": 10 }] });
    let to = dir.join("ready.isocratic");
    let args = json!({ "project": project, "folder": dir, "save_as": to, "for_person": "Dr Night" });
    let saved = ask("save_project", args.clone());
    assert_eq!(saved["structuredContent"]["runs"], 4, "{saved}");
    assert!(ask("save_project", args)["content"][0]["text"].as_str().unwrap().contains("already exists"), "never replaces a file");
    // The project carries its files, so the folder may go.
    for n in ["std1", "std2", "std3", "sample"] { fs::remove_file(dir.join(format!("{n}.csv"))).unwrap(); }
    let to = to.to_str().unwrap();
    assert_eq!(run(&["verify", to]).0, 0);
    let out: Value = serde_json::from_str(&run(&["process", to, "--json"]).1).unwrap();
    assert!((out["runs"][3]["amounts"][0]["amount"].as_f64().unwrap() - 25.0).abs() < 0.01, "{}", out["runs"][3]["amounts"][0]);
    let mut p: Value = serde_json::from_slice(&fs::read(to).unwrap()).unwrap();
    assert_eq!(p["trail"].as_array().unwrap().len(), 5);
    let last = &p["trail"][4]["entry"];
    assert_eq!((&last["who"], &last["for"]), (&json!("agent: unknown"), &json!("Dr Night")), "a person asked, but an agent did it");
    // A changed amount no longer matches the trail, and is not processed as if nothing happened.
    p["runs"][0]["amount"] = json!(100);
    fs::write(to, p.to_string()).unwrap();
    assert_eq!(run(&["process", to]).0, 1);
    p.as_object_mut().unwrap().remove("trail");
    fs::write(to, p.to_string()).unwrap();
    assert_eq!(run(&["process", to]).0, 3, "without a trail it is simply a new project, whose standards now miss their curve");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn seconds_stay_seconds() {
    let dir = std::env::temp_dir().join(format!("isocratic-unit-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    // Ten minutes with a peak at five, in seconds, and nothing that says so.
    let csv: String = (0..3000).map(|i| { let t = i as f64 * 0.2; format!("{t:.1},{:.6}\n", 1.0 + 80.0 * (-0.5 * ((t - 300.0) / 4.8f64).powi(2)).exp()) }).collect();
    let file = dir.join("bare.csv");
    fs::write(&file, &csv).unwrap();
    let name = file.to_str().unwrap();
    let top = |v: &Value| v["peaks"][0]["retention_min"].as_f64().unwrap();
    let out: Value = serde_json::from_str(&run(&["peaks", name, "--time-unit", "seconds", "--json"]).1).unwrap();
    assert!((top(&out) - 5.0).abs() < 0.01, "{}", top(&out));
    assert_eq!(out["file_notes"], Value::Null, "nothing is left to assume");
    assert_eq!(run(&["peaks", name, "--time-unit", "days"]).0, 2);
    // A project remembers it, sealed or not.
    let to = dir.join("p.isocratic");
    let saved = ask("save_project", json!({ "project": { "runs": [{ "file": "bare.csv", "time_unit": "seconds" }] }, "folder": dir, "save_as": to }));
    assert_eq!(saved["structuredContent"]["runs"], 1, "{saved}");
    fs::remove_file(&file).unwrap();
    let out: Value = serde_json::from_str(&run(&["process", to.to_str().unwrap(), "--json"]).1).unwrap();
    assert!((top(&out["runs"][0]) - 5.0).abs() < 0.01, "{}", top(&out["runs"][0]));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_project_in_the_help_works_as_it_stands() {
    for (asked, says) in [(&["help"][..], "isocratic help project"), (&["--help"], "isocratic help project"), (&["process", "--help"], "isocratic help project"), (&["peaks", "x.cdf", "-h"], "--min-height")] {
        let (code, text) = run(asked);
        assert!(code == 0 && text.contains(says), "{asked:?}: {text}");
    }
    let dir = std::env::temp_dir().join(format!("isocratic-help-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (_, example) = run(&["help", "project", "--json"]);
    let project: Value = serde_json::from_str(&example).unwrap();
    for r in project["runs"].as_array().unwrap() {
        let amount = r["amount"].as_f64().unwrap_or(if r["role"] == "blank" { 0.0 } else { 4.0 });
        // A little regular ripple stands in for noise.
        let csv: String = (0..2400).map(|i| { let t = i as f64 * 0.005; format!("{t:.3},{:.6}\n", 1.0 + 0.002 * ((i * i) % 7) as f64 + 20.0 * amount * (-0.5 * ((t - 8.47) / 0.08f64).powi(2)).exp()) }).collect();
        fs::write(dir.join(r["file"].as_str().unwrap()), format!("min,mAU\n{csv}")).unwrap();
    }
    let p = dir.join("project.json");
    fs::write(&p, &example).unwrap();
    let (code, out) = run(&["process", p.to_str().unwrap(), "--json"]);
    assert_eq!(code, 0, "{out}");
    let out: Value = serde_json::from_str(&out).unwrap();
    assert!((out["runs"][4]["amounts"][0]["amount"].as_f64().unwrap() / 40.0 - 1.0).abs() < 0.01, "ten times diluted: {}", out["runs"][4]["amounts"]);
    assert!(out["runs"][0]["amounts"][0]["peak"].is_null(), "nothing in the blank");
    // Every setting the text names is one the engine takes.
    let about = String::from_utf8(Command::new(env!("CARGO_BIN_EXE_isocratic")).args(["help", "project"]).output().unwrap().stderr).unwrap();
    for word in ["fixed_windows", "void_min", "max_rsd_percent", "peak_width_min", "internal", "time_unit", "skip", "edits"] {
        assert!(about.contains(word), "{word}");
    }
    fs::remove_dir_all(dir).unwrap();
}

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures/");

/// A folder of its own for one test, gone when the test is.
struct Folder(std::path::PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("isocratic-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
    fn at(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().into()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every name of a field, at any depth.
fn names(v: &Value) -> Vec<String> {
    match v {
        Value::Object(o) => o.iter().flat_map(|(k, v)| std::iter::once(k.clone()).chain(names(v))).collect(),
        Value::Array(a) => a.iter().flat_map(names).collect(),
        _ => vec![],
    }
}

#[test]
fn a_run_in_millilitres_never_says_minutes() {
    let file = format!("{FILES}unicorn.zip");
    let v: Value = serde_json::from_str(&run(&["peaks", &file, "--json"]).1).unwrap();
    assert_eq!((&v["measured_in"], &v["area_unit"]), (&json!("ml"), &json!("mAU x ml")));
    assert!((v["peaks"][0]["retention_ml"].as_f64().unwrap() + 12.228).abs() < 0.01, "{}", v["peaks"][0]);
    assert!(!names(&v).iter().any(|n| n.ends_with("_min")), "{:?}", names(&v));
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| ["min", "minute", "minutes"].contains(&w) || w.ends_with("_min"));
    for command in ["peaks", "read"] {
        let (code, text) = run(&[command, &file]);
        assert!(code == 0 && text.contains(" ml") && !words(&text), "{text}");
    }
    assert!(run(&["trace", &file]).1.starts_with("ml,"));
    let said = ask("read_trace", json!({ "file": file, "points": 40 }))["structuredContent"].clone();
    assert!(!names(&said).iter().any(|n| n.ends_with("_min")), "{said}");
}

#[test]
fn one_run_out_of_an_archive_is_asked_for_by_number_or_name() {
    let file = format!("{FILES}chromeleon.cmbx");
    let list = ask("read_run", json!({ "file": file }))["structuredContent"].clone();
    assert_eq!(list["injections"].as_array().unwrap().len(), 3);
    // Without a choice every injection that holds something is measured.
    let (code, all) = run(&["peaks", &file, "--json"]);
    let all: Vec<Value> = all.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!((code, all.iter().map(|r| r["injection"].clone()).collect::<Vec<_>>()), (0, vec![json!(2), json!(3)]));
    let by = |i: &str| { let (code, out) = run(&["peaks", &file, "--injection", i, "--json"]); assert_eq!(code, 0, "{out}"); out };
    assert_eq!(by("3"), by("50-fold sugar standard mix  L7"));
    assert_eq!(run(&["peaks", &format!("{FILES}labsolutions.lcd"), "--injection", "2"]).0, 1);
}

#[test]
fn a_project_from_an_archive_stores_it_once_and_verifies() {
    let dir = Folder::new("archive");
    fs::copy(format!("{FILES}chromeleon.cmbx"), dir.at("week.cmbx")).unwrap();
    fs::write(dir.at("p.json"), json!({ "runs": [{ "file": "week.cmbx", "injection": 2 }, { "file": "week.cmbx", "injection": 3 }] }).to_string()).unwrap();
    let (saved, project) = (dir.at("week.isocratic"), dir.at("p.json"));
    assert_eq!(run(&["save", &project, &saved]).0, 0);
    let p: Value = serde_json::from_slice(&fs::read(&saved).unwrap()).unwrap();
    assert!(p["runs"][0]["data"].is_string() && p["runs"][1]["data"].is_null() && p["runs"][1]["data_from"] == 0);
    fs::remove_file(dir.at("week.cmbx")).unwrap();
    assert_eq!(run(&["verify", &saved]).0, 0);
    let out: Value = serde_json::from_str(&run(&["process", &saved, "--json"]).1).unwrap();
    assert_eq!(out["runs"].as_array().unwrap().len(), 2);
    assert_ne!(out["runs"][0]["peaks"], out["runs"][1]["peaks"]);
    // Pointing at a run that is not there, or at itself, is refused and not followed for ever.
    for wrong in [json!(1), json!(7), json!(-1), json!("a")] {
        let mut q = p.clone();
        q["runs"][1]["data_from"] = wrong;
        fs::write(dir.at("q.isocratic"), q.to_string()).unwrap();
        assert_ne!(run(&["process", &dir.at("q.isocratic")]).0, 0);
    }
}

/// Taking the trail out must not turn a changed project into one nobody has anything against.
#[test]
fn a_project_whose_trail_was_taken_out_says_so_and_goes_on_saying_so() {
    let dir = Folder::new("trail");
    fs::copy(format!("{FILES}chromeleon.cmbx"), dir.at("week.cmbx")).unwrap();
    fs::write(dir.at("p.json"), json!({ "runs": [{ "file": "week.cmbx", "injection": 2 }] }).to_string()).unwrap();
    // Written by hand and never saved: nothing to check, and that is all there is to say.
    let (code, said) = both(&["verify", &dir.at("p.json")]);
    assert!(code != 0 && said.contains("never saved by Isocratic"), "{said}");
    assert_eq!(run(&["save", &dir.at("p.json"), &dir.at("a.isocratic")]).0, 0);
    let mut p: Value = serde_json::from_slice(&fs::read(dir.at("a.isocratic")).unwrap()).unwrap();
    for without in [Value::Null, json!([])] {
        p["trail"] = without;
        fs::write(dir.at("b.isocratic"), p.to_string()).unwrap();
        let (code, said) = both(&["verify", &dir.at("b.isocratic")]);
        assert!(code != 0 && said.contains("cannot vouch for this project"), "{said}");
    }
    // Saving it again gives it a new trail, whose first line tells what happened.
    assert_eq!(run(&["save", &dir.at("b.isocratic"), &dir.at("c.isocratic")]).0, 0);
    let c: Value = serde_json::from_slice(&fs::read(dir.at("c.isocratic")).unwrap()).unwrap();
    assert!(c["trail"].as_array().unwrap().iter().any(|t| t["entry"]["action"] == "Opened with a problem"), "{}", c["trail"]);
}

#[test]
fn a_waters_folder_is_one_run_from_reading_to_saving() {
    let dir = Folder::new("waters");
    let raw = dir.at("day/tea.raw");
    fs::create_dir_all(&raw).unwrap();
    let zip = fs::read(format!("{FILES}masslynx.zip")).unwrap();
    for p in isocratic_core::io::zip::Zip::read(&zip).unwrap().parts {
        fs::write(format!("{raw}/{}", p.base()), p.unpack(&mut (1 << 30)).unwrap()).unwrap();
    }
    let read: Value = serde_json::from_str(&run(&["read", &raw, "--json"]).1).unwrap();
    assert_eq!((&read["file"], &read["format"], read["spectra"]["times"].as_u64()), (&json!("tea.raw"), &json!("Waters MassLynx"), Some(60)));
    let list: Value = serde_json::from_str(&run(&["folder", &dir.at("day"), "--json"]).1).unwrap();
    assert_eq!((&list["runs"], &list["rows"][0][0]), (&json!(1), &json!("tea.raw")), "{list}");
    assert!(both(&["folder", &raw]).1.contains("this folder is one run"));
    // Saved, the project holds all it needs. The folder can go, and the project still vouches.
    fs::write(dir.at("p.json"), json!({ "runs": [{ "file": "day/tea.raw", "sha256": read["sha256"] }] }).to_string()).unwrap();
    let (code, said) = both(&["save", &dir.at("p.json"), &dir.at("a.isocratic")]);
    assert_eq!(code, 0, "{said}");
    // One byte less in the folder, and a project that points at it notices.
    let dat = format!("{raw}/_FUNC001.DAT");
    let mut b = fs::read(&dat).unwrap();
    b[3000] ^= 1;
    fs::write(&dat, b).unwrap();
    assert!(both(&["process", &dir.at("p.json")]).1.contains("changed since the project was saved"));
    fs::remove_dir_all(&raw).unwrap();
    assert_eq!(run(&["verify", &dir.at("a.isocratic")]).0, 0);
    let out: Value = serde_json::from_str(&run(&["process", &dir.at("a.isocratic"), "--json"]).1).unwrap();
    assert_eq!(out["runs"][0]["file"], "tea.raw");
    // A folder that only has the name.
    fs::create_dir_all(dir.at("empty.raw")).unwrap();
    assert!(both(&["read", &dir.at("empty.raw")]).1.contains("no trace of Waters MassLynx inside"));
}

#[test]
fn an_openlab_result_folder_opens_the_runs_inside() {
    let dir = Folder::new("sirslt");
    let folder = dir.at("day.sirslt");
    fs::create_dir_all(&folder).unwrap();
    fs::write(format!("{folder}/day.acaml"), "<x/>").unwrap();
    assert_eq!(run(&["read", &folder]).0, 1);
    fs::copy(format!("{FILES}openlab.dx"), format!("{folder}/one.dx")).unwrap();
    let v: Value = serde_json::from_str(&run(&["read", &folder, "--json"]).1).unwrap();
    assert_eq!((&v["format"], v["signals"][0]["points"].as_u64()), (&json!("Agilent OpenLab"), Some(4050)));
    assert!(v["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("spectra in this file could not be read")), "{}", v["notes"]);
    fs::copy(format!("{FILES}openlab.dx"), format!("{folder}/two.dx")).unwrap();
    let v: Value = serde_json::from_str(&run(&["read", &folder, "--json"]).1).unwrap();
    assert_eq!(v["injections"].as_array().map(Vec::len), Some(2), "{v}");
    assert_eq!(run(&["peaks", &folder, "--injection", "2"]).0, 0);
}
