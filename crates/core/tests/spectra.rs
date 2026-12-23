//! Diode-array spectra. Files and matrices here are written by the test itself, and what they should
//! give is worked out beside them or by `scripts/evenness.py`, which shares no code with the engine.
use isocratic_core::engine::Engine;
use serde_json::{json, Value};

fn open(e: &mut Engine, name: &str, b: &[u8]) -> Value {
    e.call("open", json!({ "name": name }), b).unwrap()
}

/// The open data of the article the method was checked on. It is too large to keep here, so this
/// runs only when told where it is:
/// ISOCRATIC_OPEN_DATA=folder cargo test --release --offline -- --ignored published
#[test]
#[ignore = "needs the open data, about 40 MB"]
fn published_words_come_back() {
    let home = std::path::PathBuf::from(std::env::var("ISOCRATIC_OPEN_DATA").expect("ISOCRATIC_OPEN_DATA names the folder"));
    let find = |part: &str| {
        let d = std::fs::read_dir(&home).unwrap().flatten().find(|d| d.file_name().to_string_lossy().contains(part)).unwrap();
        std::fs::read(d.path().join("DAD1.CSV")).unwrap()
    };
    for (run, blank, to, want) in [("17-37-39", "16-07-02", 2.15, [10, 0, 0]), ("17-30-47", "16-01-15", 1.36, [6, 0, 4]), ("17-42-48", "15-56-08", 1.08, [4, 2, 4])] {
        let mut e = Engine::default();
        let (r, b) = (open(&mut e, "run.csv", &find(run)), open(&mut e, "blank.csv", &find(blank)));
        let v = e.call("evenness", json!({ "run": r["id"], "blank": b["id"], "short": true }), &[]).unwrap();
        let rows: Vec<&Value> = v["peaks"].as_array().unwrap().iter().filter(|p| (0.55..to).contains(&p["at_min"].as_f64().unwrap())).collect();
        for p in &rows {
            println!("{} {} {} {} {} {}", run, p["at_min"], p["word"], p["mismatch_percent"], p["noise_percent"], p["times_noise"]);
        }
        println!("noise {}", v["noise"]);
        let count = |w: &str| rows.iter().filter(|p| p["word"] == w).count();
        assert_eq!([count("Even"), count("Uneven"), count("Mixed")], want, "{run}");
    }
}

#[test]
#[ignore]
fn demo_words() {
    let mut e = Engine::default();
    let t = std::time::Instant::now();
    let d = e.call("demo", Value::Null, &[]).unwrap();
    println!("demo {:?}", t.elapsed());
    for r in d["runs"].as_array().unwrap() {
        let id = &r["run"]["id"];
        let p = e.call("process", json!({ "method": {}, "runs": [{ "id": id }] }), &[]).unwrap();
        let spans: Vec<Value> = p["runs"][0]["peaks"].as_array().unwrap().iter().map(|p| json!({ "start_min": p["start_min"], "retention_min": p["retention_min"], "end_min": p["end_min"] })).collect();
        let v = e.call("evenness", json!({ "run": id, "peaks": spans, "short": true }), &[]).unwrap();
        println!("{} noise {}", r["run"]["sample"], v["noise"]);
        for p in v["peaks"].as_array().unwrap() {
            println!("   {} {} peak {} {} m {} n {} x {} fr {} ta {} diff {}", p["at_min"], p["highest"], p["peak"], p["word"], p["mismatch_percent"], p["noise_percent"], p["times_noise"], p["front_degrees"], p["tail_degrees"], p["differs_nm"]);
        }
    }
}
