//! Spectra from the terminal, by an agent, and through a saved project.
use serde_json::{json, Value};
use std::{fs, io::Write, process::{Command, Stdio}};

const PAIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures/spectra.uv");

fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_isocratic")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}
fn json_of(args: &[&str]) -> Value {
    let r = run(args);
    assert_eq!(r.0, 0, "{}", r.2);
    serde_json::from_str(&r.1).unwrap()
}

#[test]
fn the_terminal_says_whether_peaks_are_even() {
    let text = run(&["spectra", PAIR]).1;
    for part in ["380 spectra", "3.200 min  Mixed", "1.300 min  Even", "same spectrum", "No blank run"] {
        assert!(text.contains(part), "{part} is missing in {text}");
    }
    let v = json_of(&["spectra", PAIR, "--at", "3.2", "--nm", "360", "--json"]);
    assert_eq!(v["measured_at"], "360 nm, 4 nm wide");
    assert!(v["evenness"].is_null(), "only what was asked");
    assert_eq!(v["spectrum"]["values"].as_array().unwrap().len(), 31);
    assert_eq!(v["spectrum"]["tops_nm"], json!([268.0, 332.0]));
    let top = v["peaks"].as_array().unwrap().iter().max_by(|a, b| a["area"].as_f64().unwrap().total_cmp(&b["area"].as_f64().unwrap())).unwrap();
    assert!((top["retention_min"].as_f64().unwrap() - 3.32).abs() < 0.03, "{top}");
}

#[test]
fn slips_are_named() {
    for (args, code, says) in [(vec!["spectra"], 2, "needs a file"), (vec!["spectra", PAIR, "--at"], 2, "needs a value"), (vec!["spectra", PAIR, "--red"], 2, "no option"), (vec!["spectra", PAIR, "--nm", "900"], 1, "220 to 460"), (vec!["spectra", PAIR, "--width", "8"], 1, "wavelength"), (vec!["spectra", concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures/agilent_hplc.cdf")], 1, "holds no spectra")] {
        let r = run(&args);
        assert!(r.0 == code && r.2.contains(says), "{args:?}: {} {}", r.0, r.2);
    }
}

#[test]
fn an_agent_can_ask() {
    let mut c = Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    writeln!(i, "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "read_spectra", "arguments": { "file": PAIR } } })).unwrap();
    drop(i);
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    assert!(out.len() < 8000, "short enough to read: {}", out.len());
    let v: Value = serde_json::from_str(&out).unwrap();
    let words: Vec<&str> = v["result"]["structuredContent"]["evenness"].as_array().unwrap().iter().map(|p| p["word"].as_str().unwrap()).collect();
    assert_eq!(words, ["Even", "Mixed", "Uneven"]);
}

#[test]
fn a_project_measures_at_a_wavelength_and_keeps_it() {
    let dir = std::env::temp_dir().join(format!("isocratic-spectra-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = |n: &str| dir.join(n).to_string_lossy().into_owned();
    fs::copy(PAIR, path("a.uv")).unwrap();
    fs::write(path("p.json"), json!({ "runs": [{ "file": "a.uv", "bands": [{ "nm": 360, "width": 4 }], "signal": "360 nm, 4 nm wide" }] }).to_string()).unwrap();
    let tallest = |v: &Value| v["runs"][0]["peaks"].as_array().unwrap().iter().max_by(|a, b| a["area"].as_f64().unwrap().total_cmp(&b["area"].as_f64().unwrap())).unwrap()["retention_min"].as_f64().unwrap();
    let first = tallest(&json_of(&["process", &path("p.json"), "--json"]));
    assert!((first - 3.32).abs() < 0.03);
    let kept = path("kept.isocratic");
    assert_eq!(run(&["save", &path("p.json"), &kept]).0, 0);
    assert_eq!(run(&["verify", &kept]).0, 0);
    assert_eq!(tallest(&json_of(&["process", &kept, "--json"])), first);
    fs::remove_file(path("a.uv")).unwrap();
    let spectrum = json_of(&["spectra", &kept, "--run", "1", "--at", "3.2", "--json"]);
    assert_eq!(spectrum["spectrum"]["values"].as_array().unwrap().len(), 31);
    let trace = json_of(&["trace", &kept, "--run", "1", "--json"]);
    assert_eq!(trace["name"], "360 nm, 4 nm wide");
    fs::write(path("query.json"), json!({"project_file":kept,"run":1,"at":3.2}).to_string()).unwrap();
    assert_eq!(json_of(&["call", "read_spectra", &path("query.json")]), spectrum);
    // The wavelength changes the result, so changing it by hand is noticed.
    let mut p: Value = serde_json::from_slice(&fs::read(&kept).unwrap()).unwrap();
    p["runs"][0]["bands"][0]["nm"] = json!(270);
    fs::write(&kept, p.to_string()).unwrap();
    assert_ne!(run(&["verify", &kept]).0, 0);
    fs::remove_dir_all(dir).unwrap();
}

/// The open data once more, now as a person meets it: the peaks are those of the trace at 254 nm.
/// They end elsewhere than the ones found in the spectra, and in the shortest gradient the trace
/// shows 7 where the spectra show 10, so the words are not all the published ones.
#[test]
#[ignore = "needs the open data, about 40 MB"]
fn measured_peaks_of_the_open_data() {
    let home = std::path::PathBuf::from(std::env::var("ISOCRATIC_OPEN_DATA").expect("ISOCRATIC_OPEN_DATA names the folder"));
    let find = |part: &str| {
        let d = fs::read_dir(&home).unwrap().flatten().find(|d| d.file_name().to_string_lossy().contains(part)).unwrap();
        d.path().join("DAD1.CSV").to_string_lossy().into_owned()
    };
    let words = |args: &[&str], to: f64| {
        let v = json_of(args);
        let of = |w: &str| v["evenness"].as_array().unwrap().iter().filter(|p| (0.55..to).contains(&p["at_min"].as_f64().unwrap()) && p["word"] == w).count();
        [of("Even"), of("Uneven"), of("Mixed")]
    };
    for (run, blank, to, with, without) in [("17-37-39", "16-07-02", 2.13, [9, 1, 0], [7, 4, 0]), ("17-30-47", "16-01-15", 1.36, [6, 0, 4], [5, 2, 4]), ("17-42-48", "15-56-08", 1.08, [4, 1, 2], [2, 3, 4])] {
        assert_eq!(words(&["spectra", &find(run), "--blank", &find(blank), "--json"], to), with, "{run}");
        assert_eq!(words(&["spectra", &find(run), "--json"], to), without, "{run} without a blank");
    }
}
