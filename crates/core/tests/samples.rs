//! Checks against instrument files that are too large, or not free enough, to live here. Give their
//! folder in ISOCRATIC_SAMPLES. Without it these tests do nothing. docs/readers.md lists the files.
//!
//! The numbers come from the instrument software's own exports, or from a second reader written on
//! its own in Python.
use isocratic_core::{engine::Engine, model::Run};
use serde_json::{json, Value};
use std::path::PathBuf;

fn file(name: &str) -> Option<Vec<u8>> {
    std::fs::read(PathBuf::from(std::env::var_os("ISOCRATIC_SAMPLES")?).join(name)).map_err(|e| panic!("{name}: {e}")).ok()
}

fn open(name: &str, more: Value) -> Option<Result<Run, String>> {
    let b = file(name)?;
    let mut p = more;
    p["name"] = json!(name);
    Some(Engine::default().call("open", p, &b).map(|v| serde_json::from_value(v).unwrap()))
}

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}

/// The highest point: its value and where it lies.
fn top(run: &Run, name: &str) -> (f64, f64) {
    let s = run.signals.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no {name} in {:?}", run.signals.iter().map(|s| &s.name).collect::<Vec<_>>()));
    let (i, v) = s.values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    (*v, s.time(i))
}

#[test]
fn unicorn_results() {
    let Some(run) = open("open/unicorn7-real-mit/fs_sample.zip", json!({})) else { return };
    let run = run.unwrap();
    println!("{} | {} | {} | {} | {:#?}", run.format, run.sample, run.method, run.acquired, run.notes);
    println!("{:?}", run.signals.iter().map(|s| (&s.name, &s.units, s.values.len(), s.start_min, s.step_min)).collect::<Vec<_>>());
    println!("{:?}", run.marks);
    let uv = &run.signals[0];
    assert_eq!((uv.name.as_str(), uv.units.as_str(), uv.axis.as_deref(), run.signals.len()), ("UV 1_280", "mAU", Some("ml"), 20));
    close(uv.start_min, -13.57932, 1e-4);
    close(uv.time(uv.values.len() - 1), 15.770191 - 13.57932, 1e-4);
    assert_eq!(uv.vendor.len(), 20);
    let v = &uv.vendor[0];
    close(v.area, 3.3915, 1e-3);
    close(v.retention_min, -12.21977, 1e-4);
    let run = open("open/unicorn7-real-mit/fs_pd1_sec.zip", json!({})).unwrap().unwrap();
    println!("{:?} {:?} {:?}", run.notes, run.marks, run.signals.iter().map(|s| (&s.name, s.values.len())).collect::<Vec<_>>());
    close(top(&run, &run.signals[0].name).0, 1352.2596, 0.2);
    let run = open("open/unicorn-zip-mit/unicorn_1.zip", json!({})).unwrap().unwrap();
    println!("{:?} {:?} {:?}", run.notes, run.marks, run.signals.iter().map(|s| (&s.name, s.values.len(), s.start_min, s.step_min)).collect::<Vec<_>>());
    for f in ["unicorn_empty_curve", "unicorn_multiple_chromatograms"] {
        let run = open(&format!("open/unicorn-zip-mit/{f}.zip"), json!({})).unwrap();
        match run { Ok(run) => println!("{f} {:?} {:?}", run.notes, run.signals.iter().map(|s| (&s.name, s.values.len())).collect::<Vec<_>>()), Err(e) => println!("{f} ERR {e}") }
    }
}

#[test]
fn unicorn_text() {
    let Some(run) = open("open/unicorn-asc-shimadzu-txt-mit/2018_0821SEC_detergentENaC.csv", json!({})) else { return };
    let run = run.unwrap();
    println!("{:?} {:?} {:?}", run.notes, &run.marks[..5.min(run.marks.len())], run.signals.iter().map(|s| (&s.name, &s.units, s.values.len(), s.start_min, s.step_min, s.time(s.values.len() - 1))).collect::<Vec<_>>());
    let run = open("open/unicorn7-real-mit/sec_semicolon_unicorn7.csv", json!({})).unwrap().unwrap();
    println!("{:?} {:?} {:?}", run.notes, run.marks, run.signals.iter().map(|s| (&s.name, &s.units, &s.axis, s.values.len(), s.start_min, s.step_min, s.time(s.values.len() - 1))).collect::<Vec<_>>());
}

#[test]
fn shimadzu_files() {
    let Some(run) = open("open/shimadzu-lcd-mit/multichannel_chrom.lcd", json!({})) else { return };
    let run = run.unwrap();
    println!("{} | {} | {} | {} | {} | {:?} {:?}", run.format, run.sample, run.method, run.acquired, run.operator, run.notes, run.hints);
    let s = &run.signals;
    println!("{:?}", s.iter().map(|s| (&s.name, &s.units, s.values.len(), s.start_min)).collect::<Vec<_>>());
    assert_eq!((s.len(), s[0].values.len(), s[2].values.len(), s[0].units.as_str()), (3, 3359, 3360, "mV"));
    for (k, first, at, value, most) in [(0, 0.0183333, 15.36, 0.119209, 1.714468), (1, 0.0183333, 15.36, 0.137591, 187.273335), (2, 0.0083333, 11.391667, 0.0240096, 49.643501)] {
        close(s[k].start_min, first, 1e-6);
        close(s[k].values[1000], value, 1e-6);
        let (v, t) = top(&run, &s[k].name);
        close(v, most, 1e-6);
        close(t, at, 1e-2);
    }
    // LabSolutions' own export of the same file.
    let text = open("open/shimadzu-lcd-mit/multichannel_chrom.txt", json!({})).unwrap().unwrap();
    for (a, b) in s.iter().zip(&text.signals) {
        println!("{} {} {}", a.name, b.name, b.values.len());
        let shift = b.values.len() - a.values.len();
        let worst = a.values.iter().zip(&b.values[shift..]).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
        assert!(worst < 0.00051, "{worst} mV");
        assert!(a.name.starts_with(&b.name));
    }
    let run = open("open/shimadzu-gcd-cc0/FS19_214.gcd", json!({})).unwrap().unwrap();
    println!("{} | {} | {:?} {:?} {}", run.sample, run.acquired, run.notes, run.signals[0].name, run.signals[0].units);
    let s = &run.signals[0];
    assert_eq!(s.values.len(), 66_255);
    close(s.values[0], -361.80001, 1e-4);
    let (v, t) = top(&run, &s.name);
    close(v, 347_432.105, 1e-3);
    close(t, 10.335, 1e-3);
    let e = open("open/shimadzu-lcd-pda-cc0/shimadzu_tlm_sim.lcd", json!({})).unwrap().unwrap_err();
    println!("{e}");
    let run = open("reference/shimadzu-pda/Anthocyanin.lcd", json!({})).unwrap().unwrap();
    println!("{:?} {:?}", run.notes, run.signals.iter().map(|s| (&s.name, s.values.len(), &s.units)).collect::<Vec<_>>());
    let text = open("reference/shimadzu-pda/shimadzuDAD_Anthocyanin.txt", json!({})).unwrap().unwrap();
    println!("{:?} {:?}", text.notes, text.signals.iter().map(|s| (&s.name, s.values.len(), &s.units, s.values.iter().fold(0.0f64, |m, v| m.max(*v)), s.vendor.len())).collect::<Vec<_>>());
    let worst = run.signals[0].values.iter().zip(&text.signals[0].values).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    println!("worst {worst} {} {}", run.signals[0].values.len(), text.signals[0].values.len());
}

#[test]
fn chromeleon_archives() {
    let name = "open/chromeleon-cmbx-ccby/milks_sugars.cmbx";
    let Some(b) = file(name) else { return };
    let list = Engine::default().call("inside", json!({}), &b).unwrap();
    println!("{} {} {}", list["injections"].as_array().unwrap().len(), list["injections"][0], list["injections"][7]);
    println!("{}", open(name, json!({})).unwrap().unwrap_err());
    let run = open(name, json!({ "injection": 8 })).unwrap().unwrap();
    println!("{} {:?} {:?}", run.sample, run.notes, run.signals.iter().map(|s| (&s.name, s.values.len())).collect::<Vec<_>>());
    let s = &run.signals[0];
    assert_eq!((s.name.as_str(), s.values.len()), ("ED_1", 9241));
    close(s.start_min, 0.0005, 1e-9);
    close(s.time(9240), 77.0005, 1e-6);
    close(s.values[0], 0.00255, 1e-7);
    close(s.values[1000], -0.52875, 1e-7);
    let (v, t) = top(&run, "ED_1");
    close(v, 498.022757, 1e-6);
    close(t, 10.142167, 1e-5);
    let text = open("open/chromeleon-cmbx-ccby/200uL_std_mix.txt", json!({})).unwrap().unwrap();
    let worst = s.values.iter().zip(&text.signals[0].values).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    assert!(worst < 1e-6, "{worst}");
    // Two members are damaged. Every other injection must open, and those two with what is left.
    let mut notes = vec![];
    for i in list["injections"].as_array().unwrap().iter().filter(|i| i["empty"] == false) {
        match open(name, json!({ "injection": i["number"] })).unwrap() { Ok(r) => notes.extend(r.notes), Err(e) => panic!("{i}: {e}") }
    }
    println!("{:#?}", notes.iter().filter(|n| n.contains("damaged")).collect::<Vec<_>>());
    let run = open("reference/chromeleon-cmbx/jade.cmbx", json!({})).unwrap().unwrap();
    println!("{} {:?} {:?}", run.sample, run.notes, run.signals.iter().map(|s| (&s.name, s.values.len(), s.start_min, s.step_min)).collect::<Vec<_>>());
    let cdf = open("reference/chromeleon-cmbx/jade.cdf", json!({})).unwrap().unwrap();
    let (a, b) = (run.signals.iter().find(|s| s.name.starts_with("CAD")).unwrap(), &cdf.signals[0]);
    println!("{} {} {} {}", a.values.len(), b.values.len(), a.step_min, b.step_min);
    let worst = a.values.iter().zip(&b.values).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    println!("worst {worst}");
}

#[test]
fn openlab_and_ezchrom() {
    for f in ["open/openlab-dx-cc0/MeOH1.dx", "open/openlab-dx-cc0/openlab.sirslt/Norbert II-2026-05-26 16-19-41-05-00.dx", "reference/openlab-dx-gpl/agilent.dx", "reference/rainbow-agilent/teal.dx", "reference/rainbow-agilent/lime.sirslt/lime.dx", "open/openlab-rslt-mit/Sirius-single-injection-2023-09-01 07-52-44-04-00.rslt", "open/openlab-rslt-mit/Luxo HPLC-2023-09-01 07-52-44-04-00.rslt", "open/agilent-D-130-131-mit/REPORT01.CSV", "open/agilent-D-130-131-mit/Report00.CSV", "open/unicorn-asc-shimadzu-txt-mit/05_25_BB.asc", "open/unicorn-asc-shimadzu-txt-mit/new-shim-1.txt", "reference/unicorn-res/sample1.res"] {
        let Some(r) = open(f, json!({})) else { return };
        match r { Ok(r) => println!("{f}\n   {} | {} | {} | {:?} {:?}", r.format, r.sample, r.method, r.notes, r.signals.iter().map(|s| (&s.name, s.values.len(), &s.units, s.step_min)).collect::<Vec<_>>()), Err(e) => println!("{f}\n   ERR {e}") }
    }
}
