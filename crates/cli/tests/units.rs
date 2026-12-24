//! Protein purification counts in millilitres. Whatever way a result leaves the program, no number
//! of such a run may stand under a name or beside a word that says minutes.
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf, process::{Command, Stdio}};

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures/");

fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap())
}

/// One call to the agent server, and its answer.
fn ask(name: &str, arguments: Value) -> Value {
    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    writeln!(c.stdin.take().unwrap(), "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } })).unwrap();
    let o = c.wait_with_output().unwrap();
    let r: Value = serde_json::from_slice(&o.stdout).unwrap();
    let text = r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}"));
    serde_json::from_str(text).unwrap_or_else(|_| json!(text))
}

fn place(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("isocratic-units-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn never_minutes(what: &str, text: &str) {
    for bad in ["retention_min", "start_min", "end_min", "width_half_min", "peak_width_min", "(min)", " min\"", " min,", " min ", " min."] {
        assert!(!text.contains(bad), "{what} says {bad}: {text}");
    }
}

#[test]
fn an_agent_never_reads_minutes_for_a_volume() {
    let file = format!("{FILES}unicorn.zip");
    let peaks = ask("find_peaks", json!({ "file": file }));
    assert_eq!((peaks["measured_in"].as_str(), peaks["area_unit"].as_str(), peaks["columns"][1].as_str()), (Some("ml"), Some("mAU x ml"), Some("retention_ml")));
    let look = ask("look", json!({ "file": file, "peak": 1 }));
    assert_eq!((look["measured_in"].as_str(), look["columns"][2].as_str()), (Some("ml"), Some("retention_ml")));
    let tried = ask("try_changes", json!({ "file": file, "changes": [{ "run": 1, "edit": { "kind": "remove", "start_min": 0, "end_min": 200 } }] }));
    assert_eq!(tried["tried"][0], "Run 1: peaks removed from 0 to 200 ml");
    assert_eq!(tried["unnamed_peaks"]["columns"][1], "retention_ml");
    for (name, v) in [("find_peaks", &peaks), ("look", &look), ("try_changes", &tried)] {
        never_minutes(name, &v.to_string());
    }
}

/// The peak at -3.08 ml is wide and has a narrow neighbour within its width. The edit is far away.
#[test]
fn a_peak_far_from_an_edit_is_not_said_to_change() {
    let v = ask("try_changes", json!({ "file": format!("{FILES}unicorn.zip"), "changes": [{ "run": 1, "edit": { "kind": "remove", "start_min": 0, "end_min": 200 } }] }));
    let rows = v["unnamed_peaks"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows.iter().all(|r| r[1].as_f64().unwrap() > 0.0 && r[3] == "gone"), "{rows:?}");
}

#[test]
fn files_for_other_programs_name_the_unit() {
    let (d, file) = (place("files"), format!("{FILES}unicorn.zip"));
    let to = |n: &str| d.join(n).to_string_lossy().into_owned();
    assert_eq!(run(&["export", &file, &to("a.csv")]).0, 0);
    let csv = fs::read_to_string(to("a.csv")).unwrap();
    let mut lines = csv.lines();
    let heading = lines.next().unwrap();
    assert!(heading.contains(",retention,") && heading.ends_with(",measured_in") && lines.all(|l| l.ends_with(",ml")), "{heading}");
    // An AIA file knows only time, so there is none for a volume, and nothing is left behind.
    let (code, said) = run(&["export", &file, &to("a.cdf")]);
    assert!(code == 1 && said.contains("measured along ml") && !d.join("a.cdf").exists(), "{said}");
    // A run in minutes keeps the headings it always had.
    assert_eq!(run(&["export", &format!("{FILES}chemstation/DAD1A.ch"), &to("b.csv")]).0, 0);
    let heading = fs::read_to_string(to("b.csv")).unwrap().lines().next().unwrap().to_string();
    assert!(heading.contains(",retention_min,") && !heading.contains("measured_in"), "{heading}");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_run_in_the_other_unit_is_named_and_not_quantified() {
    let d = place("mixed");
    let p = d.join("p.json");
    let runs = json!([{ "file": format!("{FILES}unicorn.zip") }, { "file": format!("{FILES}chemstation/DAD1A.ch") }]);
    fs::write(&p, json!({ "method": { "compounds": [{ "name": "Protein", "retention_min": 0.86, "window_min": 0.2 }] }, "runs": runs }).to_string()).unwrap();
    let (code, out) = run(&["process", &p.to_string_lossy(), "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, v["measured_in"].as_str(), v["failed"].as_u64()), (3, Some("ml"), Some(1)));
    assert_eq!((v["runs"][0]["measured_in"].as_str(), v["runs"][1]["measured_in"].as_str()), (Some("ml"), Some("min")));
    assert!(v["runs"][0]["peaks"][0]["retention_ml"].is_number() && v["runs"][1]["peaks"][0]["retention_min"].is_number());
    assert!(v["runs"][0]["amounts"][0]["peak"].is_number() && v["runs"][1]["amounts"][0]["peak"].is_null());
    assert_eq!((v["failed_checks"][0]["run"].as_u64(), v["failed_checks"][0]["check"].as_str()), (Some(2), Some("Fits the method")));
    // Side by side in one table, each row says its own unit.
    let t = d.join("t.csv").to_string_lossy().into_owned();
    assert_eq!(run(&["table", &p.to_string_lossy(), "peaks", &t]).0, 0);
    let t = fs::read_to_string(t).unwrap();
    assert!(!t.contains("(min)") && t.contains(",ml,mAU x ml") && t.contains(",min,"), "{t}");
    fs::remove_dir_all(d).unwrap();
}

/// The heading of an amount is its own unit, never the unit of the retention.
#[test]
fn the_workbook_keeps_the_two_units_apart() {
    let d = place("book");
    let to = d.join("demo.xlsx");
    assert_eq!(run(&["export", "demo", &to.to_string_lossy()]).0, 0);
    let book = fs::read(&to).unwrap();
    let text: String = isocratic_core::io::zip::Zip::read(&book).unwrap().parts.iter().filter(|p| p.ends(".xml")).map(|p| String::from_utf8(p.unpack(&mut (1 << 26)).unwrap()).unwrap()).collect();
    for want in ["Retention (min)", "Amount (mg/L)"] {
        assert!(text.contains(want), "no heading {want}");
    }
    assert!(!text.contains("Amount (min)"));
    fs::remove_dir_all(d).unwrap();
}

/// Six runs in millilitres, one of them late, and a stray one in minutes. Nothing about them may be
/// told in minutes, and the stray one is named instead of being lined up.
#[test]
fn runs_side_by_side_keep_their_unit() {
    let d = place("beside");
    let write = |name: &str, head: &str, late: f64| {
        let rows: String = (0..1500).map(|i| {
            let t = i as f64 / 100.0;
            // Ripples in place of noise, different in every run.
            let y: f64 = [(4.0, 60.0), (7.5, 100.0), (11.0, 40.0)].iter().map(|(c, h)| h * (-((t - c - late) / 0.12f64).powi(2) / 2.0).exp()).sum::<f64>() + 0.02 * (i as f64 * (1.7 + late)).sin();
            format!("{t},{y}\n")
        }).collect();
        fs::write(d.join(name), format!("{head},Signal (mAU)\n{rows}")).unwrap();
    };
    for (i, late) in [0.0, 0.004, -0.003, 0.002, 0.3, -0.002, 0.001].iter().enumerate() {
        write(&format!("run {i}.csv"), "ml", *late);
    }
    write("stray.csv", "Time (min)", 0.0);
    let v = ask("compare_runs", json!({ "files": [d], "table": true }));
    let text = v.to_string();
    never_minutes("compare_runs", &text.replace("measured in min,", ""));
    assert_eq!(v["measured_in"], "ml", "{text}");
    let odd = |name: &str| v["differ"].as_array().unwrap().iter().find(|r| r["file"] == name).unwrap_or_else(|| panic!("{name}: {text}")).clone();
    assert_eq!(v["differ"].as_array().unwrap().len(), 2, "{text}");
    let late = odd("run 4.csv");
    assert_eq!(late["what"], json!(["0.30 ml late throughout"]));
    assert!((late["late_ml"].as_f64().unwrap() - 0.3).abs() < 0.01, "{late}");
    assert_eq!(odd("stray.csv")["what"], json!(["Not measured along the same axis"]));
    assert_eq!(v["table"][0].as_array().unwrap()[2..], [json!("4.00 ml"), json!("7.50 ml"), json!("11.00 ml")]);
    let (code, said) = run(&["together", &d.to_string_lossy(), "--json"]);
    assert_eq!(code, 0);
    never_minutes("together --json", &said.replace("is measured in min,", ""));
    fs::remove_dir_all(d).unwrap();
}

/// What `time_unit` asks for has to arrive, over the agent server too.
#[test]
fn an_agent_can_settle_the_time_unit_and_the_injection() {
    let d = place("asked");
    let f = d.join("bare.csv");
    let rows: String = (0..200).map(|i| format!("{i},{}\n", 100.0 * (-((i as f64 - 100.0) / 6.0).powi(2) / 2.0).exp())).collect();
    fs::write(&f, format!("time,signal\n{rows}")).unwrap();
    let top = |unit: &str| ask("find_peaks", json!({ "file": f, "time_unit": unit }))["rows"][0][1].as_f64().unwrap();
    assert!((top("minutes") - 100.0).abs() < 0.01 && (top("seconds") - 100.0 / 60.0).abs() < 0.001);
    let archive = format!("{FILES}chromeleon.cmbx");
    let whole = ask("read_run", json!({ "file": archive }));
    assert_eq!(whole["injections"].as_array().unwrap().len(), 3);
    assert_eq!(ask("find_peaks", json!({ "file": archive, "injection": 2 }))["sample"], whole["injections"][1]["name"]);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn one_run_of_a_sequence_says_the_unit_of_its_amounts() {
    let (code, out) = run(&["demo", "--run", "9"]);
    assert!(code == 0 && out.contains("Times in min, areas in mAU × s, amounts in mg/L"), "{out}");
    let (_, peaks) = run(&["peaks", &format!("{FILES}minutes.cdf")]);
    assert!(!peaks.contains("amounts in"), "a run without a method has none: {peaks}");
}
