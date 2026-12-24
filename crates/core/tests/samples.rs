//! Checks against instrument files that are too large, or not free enough, to live here. Give their
//! folder in ISOCRATIC_SAMPLES. Without it these tests do nothing. docs/readers.md lists the files.
//!
//! The numbers come from the instrument software's own exports, or from a second reader written on
//! its own in Python.
use isocratic_core::{engine::Engine, io::masslynx, model::Run};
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
    let uv = &run.signals[0];
    assert_eq!((uv.name.as_str(), uv.units.as_str(), uv.axis.as_deref(), run.signals.len()), ("UV 1_280", "mAU", Some("ml"), 20));
    close(uv.start_min, -13.57932, 1e-4);
    close(uv.time(uv.values.len() - 1), 15.770191 - 13.57932, 1e-4);
    assert_eq!(uv.vendor.len(), 20);
    let v = &uv.vendor[0];
    close(v.area, 3.3915, 1e-3);
    close(v.retention_min, -12.21977, 1e-4);
    let run = open("open/unicorn7-real-mit/fs_pd1_sec.zip", json!({})).unwrap().unwrap();
    close(top(&run, &run.signals[0].name).0, 1352.2596, 0.2);
    let run = open("open/unicorn-zip-mit/unicorn_1.zip", json!({})).unwrap().unwrap();
    assert!(run.notes[0].contains("UV 1_280 (51344 points announced, 19 there)"), "{:?}", run.notes);
    assert!(run.signals.iter().any(|s| s.name.contains("Q1") && s.values.len() > 30));
    for f in ["unicorn_empty_curve", "unicorn_multiple_chromatograms"] {
        let run = open(&format!("open/unicorn-zip-mit/{f}.zip"), json!({})).unwrap();
        // Made by hand without the record header a real file has.
        assert!(run.unwrap_err().contains("not laid out as expected"), "{f}");
    }
}

#[test]
fn unicorn_text() {
    let Some(run) = open("open/unicorn-asc-shimadzu-txt-mit/2018_0821SEC_detergentENaC.csv", json!({})) else { return };
    let run = run.unwrap();
    let uv = &run.signals[0];
    assert_eq!((uv.name.as_str(), uv.axis.as_deref(), uv.values.len()), ("UV", Some("ml"), 27_197));
    close(uv.time(27_196), 22.609529, 1e-6);
    assert_eq!(run.marks[1].text, "2");
    let run = open("open/unicorn7-real-mit/sec_semicolon_unicorn7.csv", json!({})).unwrap().unwrap();
    let uv = &run.signals[0];
    // Printed in minutes, so it stays in minutes.
    assert_eq!((uv.name.as_str(), uv.axis.as_ref(), uv.values.len(), run.marks.len()), ("UV 1_280", None, 3001, 6));
    close(uv.time(3000), 60.0, 1e-6);
}

/// A folder of a Waters run, as the page and the terminal pack it.
fn waters(name: &str) -> Option<Vec<u8>> {
    let home = PathBuf::from(std::env::var_os("ISOCRATIC_SAMPLES")?).join(name);
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&home).unwrap_or_else(|e| panic!("{name}: {e}")).flatten().map(|f| (f.file_name().into_string().unwrap(), std::fs::read(f.path()).unwrap())).collect();
    files.sort();
    let names: Vec<(String, usize)> = files.iter().map(|f| (f.0.clone(), f.1.len())).collect();
    let functions = files.iter().find(|f| f.0.eq_ignore_ascii_case("_FUNCTNS.INF")).map_or(vec![], |f| f.1.clone());
    Some(masslynx::pack(masslynx::wanted(&names, &functions).into_iter().map(|i| files[i].clone()).collect()).unwrap())
}

#[test]
fn waters_masslynx_runs() {
    let Some(b) = waters("reference/waters-raw/violet.raw") else { return };
    let mut e = Engine::default();
    let answer = e.call("open", json!({ "name": "violet.raw" }), &b).unwrap();
    let id = answer["id"].clone();
    let run: Run = serde_json::from_value(answer).unwrap();
    let s = run.spectra.as_ref().unwrap();
    assert_eq!((s.times, s.wavelengths, s.start_nm), (24_001, 190, 210.02));
    // MassLynx recorded three wavelengths beside the spectra, each the mean over 4.8 nm. The spectra
    // must give them back, or their wavelengths or their scale are wrong.
    for (k, (name, nm, most)) in [("PDA Ch1 220nm@4.8nm", 220.0, 1333.7125), ("PDA Ch2 254nm@4.8nm", 254.0, 54.428), ("PDA Ch3 280nm@4.8nm", 280.0, 212.0092)].into_iter().enumerate() {
        assert_eq!((run.signals[k].name.as_str(), run.signals[k].units.as_str()), (name, "mAU"));
        let (theirs, at) = top(&run, name);
        close(theirs, most, 1e-4);
        close(at, 1.6154, 1e-4);
        let made = e.call("bands", json!({ "run": id, "bands": [{ "nm": nm, "width": 4.8 }] }), &[]).unwrap();
        let ours: Vec<f64> = serde_json::from_value(made["signals"][0]["values"].clone()).unwrap();
        close(ours.iter().cloned().fold(0.0, f64::max) / theirs, 1.0, 0.0015);
    }
    assert!(run.notes.iter().any(|n| n.contains("scale of 1000 for ELSD Signal")));

    // Every number as another reader printed it: rainbow, by its authors, for their own tests.
    let b = waters("reference/waters-raw/blue.raw").unwrap();
    let answer = e.call("open", json!({ "name": "blue.raw" }), &b).unwrap();
    let id = answer["id"].clone();
    let run: Run = serde_json::from_value(answer).unwrap();
    assert_eq!((run.signals.len(), run.signals[0].name.as_str(), run.signals[0].units.as_str(), run.signals[0].values.len()), (1, "CAD", "mV", 765));
    let table = String::from_utf8(file("reference/waters-raw/expected/blue_FUNC002.csv").unwrap()).unwrap();
    let mut same = 0;
    for l in table.lines().skip(1) {
        let theirs: Vec<f64> = l.split(',').map(|v| v.parse().unwrap()).collect();
        let v = e.call("spectrum", json!({ "run": id, "at_min": theirs[0] }), &[]).unwrap();
        close(v["at_min"].as_f64().unwrap(), theirs[0], 1e-4);
        let ours: Vec<f64> = serde_json::from_value(v["values"].clone()).unwrap();
        assert!(theirs[1..].iter().zip(&ours).all(|(a, b)| (a / 1000.0 - b).abs() <= 5.1e-6 * b.abs() + 1e-9), "{}", theirs[0]);
        same += ours.len();
    }
    assert_eq!(same, 570_190);

    let r = |name: &str| open_bytes(name, &waters(name).unwrap());
    let run = r("open/waters-raw-pda-mit").unwrap();
    assert_eq!(run.spectra.map(|s| (s.times, s.wavelengths)), Some((4801, 191)));
    let run = r("reference/waters-raw/indigo.raw").unwrap();
    assert_eq!(run.signals.iter().map(|s| (s.name.as_str(), s.values.len())).collect::<Vec<_>>(), [("Channel 1", 3120), ("Channel 2", 3120)]);
    assert!(r("reference/waters-raw/turquoise.raw").unwrap_err().contains("holds mass spectra, and no trace of another detector"));
}

fn open_bytes(name: &str, b: &[u8]) -> Result<Run, String> {
    Engine::default().call("open", json!({ "name": name }), b).map(|v| serde_json::from_value(v).unwrap())
}

#[test]
fn shimadzu_files() {
    let Some(run) = open("open/shimadzu-lcd-mit/multichannel_chrom.lcd", json!({})) else { return };
    let run = run.unwrap();
    let s = &run.signals;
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
        let shift = b.values.len() - a.values.len();
        let worst = a.values.iter().zip(&b.values[shift..]).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
        assert!(worst < 0.00051, "{worst} mV");
        assert!(a.name.starts_with(&b.name));
    }
    let run = open("open/shimadzu-gcd-cc0/FS19_214.gcd", json!({})).unwrap().unwrap();
    assert_eq!((run.signals[0].name.as_str(), run.signals[0].units.as_str()), ("SFID1", "uV"));
    let s = &run.signals[0];
    assert_eq!(s.values.len(), 66_255);
    close(s.values[0], -361.80001, 1e-4);
    let (v, t) = top(&run, &s.name);
    close(v, 347_432.105, 1e-3);
    close(t, 10.335, 1e-3);
    let run = open("open/shimadzu-lcd-pda-cc0/shimadzu_tlm_sim.lcd", json!({})).unwrap().unwrap();
    let s = run.spectra.as_ref().unwrap();
    assert_eq!((s.times, s.wavelengths), (1876, 488));
    close(s.time(1875), 20.0, 1e-9);
    assert!(run.notes.iter().any(|n| n.contains("mass spectra")), "{:?}", run.notes);
    let mut e = Engine::default();
    let answer = e.call("open", json!({ "name": "Anthocyanin.lcd" }), &file("reference/shimadzu-pda/Anthocyanin.lcd").unwrap()).unwrap();
    let id = answer["id"].clone();
    let run: Run = serde_json::from_value(answer).unwrap();
    assert_eq!((run.signals.len(), run.signals[0].name.as_str(), run.signals[0].values.len()), (1, "AD2", 30_000));
    // Every one of the 1.5 million values LabSolutions exported, and every wavelength.
    let s = run.spectra.as_ref().unwrap();
    let printed = String::from_utf8_lossy(&file("reference/shimadzu-pda/shimadzuDAD_Anthocyanin.txt").unwrap()).replace(',', ".");
    let mut rows = printed.lines().skip_while(|l| *l != "[PDA 3D]").skip_while(|l| !l.starts_with("R.Time")).skip(1);
    let row = |l: &str| l.split('\t').skip(1).filter_map(|v| v.trim().parse::<f64>().ok()).collect::<Vec<f64>>();
    assert_eq!(row(rows.next().unwrap()), s.nms.iter().map(|v| (v * 100.0).round()).collect::<Vec<_>>());
    let mut same = 0;
    for (i, l) in rows.take(s.times).enumerate() {
        let theirs = row(l);
        let v = e.call("spectrum", json!({ "run": id, "at_min": s.time(i) }), &[]).unwrap();
        let ours: Vec<f64> = serde_json::from_value(v["values"].clone()).unwrap();
        assert_eq!((theirs.len(), ours.len()), (s.wavelengths, s.wavelengths));
        // They print whole microabsorbance units, and the engine answers with six digits.
        assert!(theirs.iter().zip(&ours).all(|(a, b)| (a / 1000.0 - b).abs() <= 5.1e-6 * b.abs() + 1e-9), "row {i}");
        same += theirs.len();
    }
    assert_eq!(same, 1_537_992);
    let text = open("reference/shimadzu-pda/shimadzuDAD_Anthocyanin.txt", json!({})).unwrap().unwrap();
    // 3,849.65 mAU at 214 nm, once the factor of 1,000 is taken out.
    close(top(&text, "Ch2, 214 nm").0, 3849.653, 1e-3);
    assert!(text.notes[0].contains("a thousand times too large"));
    let worst = run.signals[0].values.iter().zip(&text.signals[0].values[1..]).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    // LabSolutions prints one row more at the start, and three decimals.
    assert!(worst < 0.00051, "{worst} mV");
}

#[test]
fn chromeleon_archives() {
    let name = "open/chromeleon-cmbx-ccby/milks_sugars.cmbx";
    let Some(b) = file(name) else { return };
    let list = Engine::default().call("inside", json!({}), &b).unwrap();
    assert_eq!((list["injections"].as_array().unwrap().len(), list["injections"][0]["empty"].as_bool()), (97, Some(true)));
    assert!(open(name, json!({})).unwrap().unwrap_err().contains("holds 96 injections"));
    let run = open(name, json!({ "injection": 8 })).unwrap().unwrap();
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
    // Two members are damaged: a pressure trace, which is left out by name, and an audit trail, which nobody reads.
    let mut notes = vec![];
    for i in list["injections"].as_array().unwrap().iter().filter(|i| i["empty"] == false) {
        match open(name, json!({ "injection": i["number"] })).unwrap() { Ok(r) => notes.extend(r.notes), Err(e) => panic!("{i}: {e}") }
    }
    assert_eq!(notes.iter().filter(|n| n.contains("damaged")).collect::<Vec<_>>(), ["Left out: Pump_1_Pressure (it is damaged)."]);
    let run = open("reference/chromeleon-cmbx/jade.cmbx", json!({})).unwrap().unwrap();
    let cdf = open("reference/chromeleon-cmbx/jade.cdf", json!({})).unwrap().unwrap();
    let (a, b) = (run.signals.iter().find(|s| s.name.starts_with("CAD")).unwrap(), &cdf.signals[0]);
    assert_eq!((a.values.len(), b.values.len()), (3601, 3601));
    let worst = a.values.iter().zip(&b.values).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    assert!(worst < 1e-6, "{worst}");
}

#[test]
fn openlab_and_ezchrom() {
    for (f, want) in [
        ("open/openlab-dx-cc0/MeOH1.dx", Ok(("Agilent OpenLab", 5, 4050))),
        ("open/openlab-dx-cc0/openlab.sirslt/Norbert II-2026-05-26 16-19-41-05-00.dx", Ok(("Agilent OpenLab", 4, 1500))),
        ("reference/openlab-dx-gpl/agilent.dx", Ok(("Agilent OpenLab", 1, 10000))),
        ("reference/rainbow-agilent/lime.sirslt/lime.dx", Ok(("Agilent OpenLab", 1, 3300))),
        // The run inside is cut off, and so it is in the original.
        ("open/openlab-rslt-mit/Sirius-single-injection-2023-09-01 07-52-44-04-00.rslt", Err("the end of the file is missing")),
        ("open/openlab-rslt-mit/Luxo HPLC-2023-09-01 07-52-44-04-00.rslt", Err("holds 10 injections")),
        ("open/agilent-D-130-131-mit/REPORT01.CSV", Err("not a trace")),
        ("open/agilent-D-130-131-mit/Report00.CSV", Err("not a trace")),
        ("open/unicorn-asc-shimadzu-txt-mit/05_25_BB.asc", Ok(("EZChrom text", 2, 6001))),
        ("open/unicorn-asc-shimadzu-txt-mit/new-shim-1.txt", Ok(("LabSolutions text", 3, 2401))),
        ("reference/unicorn-res/sample1.res", Err("UNICORN 3 to 5")),
    ] {
        let Some(r) = open(f, json!({})) else { return };
        match (r, want) {
            (Ok(r), Ok((format, signals, points))) => assert_eq!((r.format.as_str(), r.signals.len(), r.signals[0].values.len()), (format, signals, points), "{f}"),
            (Err(e), Err(part)) => assert!(e.contains(part), "{f}: {e}"),
            (r, _) => panic!("{f}: {:?}", r.map(|r| r.notes)),
        }
    }
}

/// The detector is at its limit for much of this run, so the ground lies far below what looks like it.
/// The instrument's own table has 23 peaks on this trace.
#[test]
fn a_run_at_the_limit_of_the_detector_keeps_its_tall_peaks() {
    let Some(b) = file("reference/shimadzu-pda/shimadzuDAD_Anthocyanin.txt") else { return };
    let run: Run = serde_json::from_value(Engine::default().call("open", json!({ "name": "a.txt" }), &b).unwrap()).unwrap();
    let sig = run.signals.iter().find(|s| s.name.contains("AD2")).unwrap();
    let found = isocratic_core::integrate::find(sig, &Default::default());
    let tall = found.peaks.iter().filter(|p| p.height > 100.0).count();
    assert!(tall >= 18, "{tall} of {}", found.peaks.len());
}
