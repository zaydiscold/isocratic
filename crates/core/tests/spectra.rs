//! Diode-array spectra. Files and matrices here are written by the test itself, and what they should
//! give is worked out beside them or by `scripts/evenness.py`, which shares no code with the engine.
use isocratic_core::engine::Engine;
use serde_json::{json, Value};

const PAIR: &[u8] = include_bytes!("fixtures/spectra.uv");

fn near(got: &Value, want: f64, off: f64) {
    let v = got.as_f64().unwrap_or(f64::NAN);
    assert!((v - want).abs() <= off, "{v}, not {want}");
}
fn ask(e: &mut Engine, op: &str, p: Value) -> Value {
    e.call(op, p, &[]).unwrap()
}
fn floats(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}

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

/// ChemStation's own export of the same spectra, number by number.
/// ISOCRATIC_OPEN_UV=folder with DAD1.UV and DAD1.CSV
#[test]
#[ignore = "needs an open data file, about 5 MB"]
fn a_uv_file_agrees_with_its_export() {
    let home = std::path::PathBuf::from(std::env::var("ISOCRATIC_OPEN_UV").expect("ISOCRATIC_OPEN_UV names the folder"));
    let b = std::fs::read(home.join("DAD1.CSV")).unwrap();
    let text = String::from_utf16(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap();
    // Each number with half a step of its last printed digit.
    let rows: Vec<Vec<(f64, f64)>> = text.lines().skip(1).filter(|l| !l.trim().is_empty()).map(|l| l.split(',').map(|x| (x.trim().parse().unwrap(), 0.5 * 0.1f64.powi(x.trim().split_once('.').map_or(0, |d| d.1.len() as i32)))).collect()).collect();
    let mut e = Engine::default();
    let r = open(&mut e, "DAD1.UV", &std::fs::read(home.join("DAD1.UV")).unwrap());
    assert_eq!((r["spectra"]["times"].as_u64(), r["spectra"]["wavelengths"].as_u64()), (Some(rows.len() as u64), Some(rows[0].len() as u64 - 1)));
    let (mut worst, mut late) = (f64::MIN, 0f64);
    for row in &rows {
        let v = ask(&mut e, "spectrum", json!({ "run": r["id"], "at_min": row[0].0 }));
        late = late.max((v["at_min"].as_f64().unwrap() - row[0].0).abs());
        for (a, (b, half)) in floats(&v["values"]).iter().zip(&row[1..]) {
            worst = worst.max((a - b).abs() - half);
        }
    }
    println!("{} spectra, at most {worst} mAU beyond the rounding of the export, times within {late} min", rows.len());
    assert!(worst < 0.0001 && late < 1e-4, "{worst} {late}");
}

#[test]
fn a_file_of_spectra_reads_and_gets_a_trace() {
    let mut e = Engine::default();
    let r = open(&mut e, "spectra.uv", PAIR);
    assert_eq!((r["sample"].as_str(), r["operator"].as_str(), r["method"].as_str()), (Some("Made-up pair"), Some("nobody"), Some("INVENTED.M")));
    let s = &r["spectra"];
    assert_eq!((s["times"].as_u64(), s["wavelengths"].as_u64(), s["start_nm"].as_f64(), s["step_nm"].as_f64(), s["units"].as_str()), (Some(380), Some(31), Some(220.0), Some(8.0), Some("mAU")));
    assert!(s["values"].is_null(), "the numbers stay in the engine");
    // The rest of the app needs a trace, and the file has none of its own.
    assert_eq!(r["signals"].as_array().unwrap().len(), 1);
    assert_eq!(r["signals"][0]["name"], "254 nm, 4 nm wide");
    assert!(r["notes"][0].as_str().unwrap().contains("holds only spectra"));
    let h = ask(&mut e, "highest", json!({ "run": r["id"] }));
    near(&h["highest"], 61.173, 1e-4);
    near(&h["highest_at_min"], 3.2, 1e-6);
    assert_eq!(h["highest_nm"], 268.0);
    let v = ask(&mut e, "spectrum", json!({ "run": r["id"], "at_min": 0.0 }));
    for (got, want) in floats(&v["values"]).iter().zip([1.482, 1.56, 1.57]) {
        assert!((got - want).abs() < 1e-5);
    }
    assert!(v["taken_away"].is_null());
}

#[test]
fn a_spectrum_says_what_was_taken_away() {
    let mut e = Engine::default();
    let id = open(&mut e, "a.uv", PAIR)["id"].clone();
    let v = ask(&mut e, "spectrum", json!({ "run": id, "at_min": 3.2, "between": [2.9, 3.74] }));
    for (got, want) in floats(&v["values"]).iter().zip([2.53307143, 6.777, 14.11671429]) {
        assert!((got - want).abs() < 1e-4, "{got} {want}");
    }
    assert!(v["taken_away"].as_str().unwrap().contains("2.900 min to the one at 3.740 min"));
    // The run less itself is nothing.
    let b = open(&mut e, "b.uv", PAIR)["id"].clone();
    let v = ask(&mut e, "spectrum", json!({ "run": id, "blank": b, "at_min": 3.2 }));
    assert!(floats(&v["values"]).iter().all(|x| x.abs() < 1e-5));
    assert!(v["taken_away"].as_str().unwrap().contains("b.uv"));
}

#[test]
fn peaks_are_judged_as_the_second_route_judges_them() {
    let mut e = Engine::default();
    let id = open(&mut e, "a.uv", PAIR)["id"].clone();
    let peaks = json!([{ "start_min": 1.05, "retention_min": 1.3, "end_min": 1.7 }, { "start_min": 2.9, "retention_min": 3.2, "end_min": 3.74 }, { "start_min": 4.9, "retention_min": 5.2, "end_min": 5.74 }]);
    let v = ask(&mut e, "evenness", json!({ "run": id, "peaks": peaks }));
    let list = v["peaks"].as_array().unwrap();
    assert_eq!(list.len(), 3);
    // Numbers from scripts/evenness.py judge.
    for (p, (word, mismatch, spectra)) in list.iter().zip([("Even", 0.694488, 18), ("Mixed", 8.81742, 20), ("Uneven", 2.35625, 19)]) {
        assert_eq!((p["word"].as_str(), p["spectra"].as_u64()), (Some(word), Some(spectra)), "{p}");
        near(&p["mismatch_percent"], mismatch, 2e-4);
    }
    // The noise was put in as 0.05. The line through two noisy spectra adds to it.
    near(&v["noise"], 0.0602, 0.003);
    near(&list[1]["differs_nm"], 360.0, 8.0);
    assert!(list[1]["tail_degrees"].as_f64() > list[0]["tail_degrees"].as_f64());
    assert!(v["cannot_see"].as_str().unwrap().contains("same spectrum"));
    assert!(v["advice"].as_str().unwrap().contains("No blank run"));
    let text = v.to_string().to_lowercase();
    assert!(!text.contains("pure") && !text.contains("purity"));
    // Without being told where the peaks are it finds the same three.
    let own = ask(&mut e, "evenness", json!({ "run": id, "short": true }));
    let words: Vec<&str> = own["peaks"].as_array().unwrap().iter().map(|p| p["word"].as_str().unwrap()).collect();
    assert_eq!(words, ["Even", "Mixed", "Uneven"]);
}

#[test]
fn small_peaks_get_no_verdict() {
    let mut e = Engine::default();
    let id = open(&mut e, "a.uv", PAIR)["id"].clone();
    let v = ask(&mut e, "evenness", json!({ "run": id, "peaks": [{ "start_min": 2.0, "retention_min": 2.2, "end_min": 2.4 }, { "start_min": 1.29, "retention_min": 1.3, "end_min": 1.31 }, { "start_min": 4.0, "retention_min": 4.0, "end_min": 4.0 }] }));
    let words: Vec<&str> = v["peaks"].as_array().unwrap().iter().filter(|p| !p["peak"].is_null()).map(|p| p["word"].as_str().unwrap()).collect();
    assert_eq!(words, ["Too small to say"; 3]);
}

#[test]
fn a_wavelength_becomes_a_signal_like_any_other() {
    let mut e = Engine::default();
    let id = open(&mut e, "a.uv", PAIR)["id"].clone();
    let set = |e: &mut Engine, b: Value| e.call("bands", json!({ "run": id, "bands": b }), &[]);
    let v = set(&mut e, json!([{ "nm": 276.0, "width": 16.0 }, { "nm": 360.0 }])).unwrap();
    assert_eq!((v["first"].as_u64(), v["signals"][0]["name"].as_str(), v["signals"][1]["name"].as_str()), (Some(1), Some("276 nm, 16 nm wide"), Some("360 nm, 4 nm wide")));
    let s = &v["signals"][0];
    let at = ((3.2 - s["start_min"].as_f64().unwrap()) / s["step_min"].as_f64().unwrap()).round() as usize;
    // The spectra come 0.02 min apart here. On an even grid the very top falls between two of them.
    near(&s["values"][at], 56.210333, 0.4);
    // It is measured like any other: 360 nm sees the second substance, which comes later.
    let top = |e: &mut Engine, k: usize| {
        let r = ask(e, "process", json!({ "method": {}, "runs": [{ "id": id, "signal": k, "bands": [] }] }));
        let p = r["runs"][0]["peaks"].as_array().unwrap().iter().max_by(|a, b| a["area"].as_f64().unwrap().total_cmp(&b["area"].as_f64().unwrap())).unwrap().clone();
        p["retention_min"].as_f64().unwrap()
    };
    assert!((top(&mut e, 1) - 3.2).abs() < 0.02);
    assert!((top(&mut e, 2) - 3.32).abs() < 0.03);
    // Setting them again changes nothing, fewer takes some away, and what was found goes with them.
    let again = set(&mut e, json!([{ "nm": 360.0 }])).unwrap();
    assert_eq!((again["first"].as_u64(), again["signals"].as_array().unwrap().len()), (Some(1), 1));
    assert!((top(&mut e, 1) - 3.32).abs() < 0.03);
    assert!(set(&mut e, json!([{ "nm": 900.0 }])).unwrap_err().contains("220 to 460 nm"));
    assert!(set(&mut e, json!([{ "nm": 300.0, "width": -1.0 }])).is_err());
    assert_eq!(set(&mut e, json!([])).unwrap()["signals"], json!([]));
}

fn cells(v: &Value) -> Vec<u16> {
    let six = |c: u8| match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, _ => 63 } as u32;
    let bytes: Vec<u8> = v["cells"].as_str().unwrap().trim_end_matches('=').as_bytes().chunks(4).flat_map(|c| { let n = c.iter().fold(0, |a, b| a << 6 | six(*b)) << (6 * (4 - c.len())); [(n >> 16) as u8, (n >> 8) as u8, n as u8].into_iter().take(c.len() - 1) }).collect();
    bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect()
}

#[test]
fn no_peak_vanishes_from_the_picture() {
    // One single point stands out of a wide field. However small the picture, it has to show.
    let (rows, cols, i, j) = (900, 40, 517, 23);
    let mut text = format!("min,{}\n", (0..cols).map(|j| (200 + 2 * j).to_string()).collect::<Vec<_>>().join(","));
    for r in 0..rows {
        text += &format!("{:.4},{}\n", r as f64 * 0.01, (0..cols).map(|c| if (r, c) == (i, j) { "50" } else { "1" }).collect::<Vec<_>>().join(","));
    }
    let mut e = Engine::default();
    let r = open(&mut e, "table.csv", text.as_bytes());
    assert_eq!((r["spectra"]["times"].as_u64(), r["spectra"]["wavelengths"].as_u64()), (Some(900), Some(40)), "a column per wavelength is spectra");
    assert_eq!(r["signals"].as_array().unwrap().len(), 1);
    for (w, h) in [(7, 5), (100, 20), (900, 40), (2000, 300)] {
        let p = ask(&mut e, "picture", json!({ "run": r["id"], "width": w, "height": h }));
        let c = cells(&p);
        assert_eq!(c.len(), w * h);
        let top = c.iter().position(|v| *v == 65535).unwrap();
        // The first row of the picture is the longest wavelength.
        let (x, y) = ((top % w) as f64 / w as f64, 1.0 - (top / w) as f64 / h as f64);
        assert!((x - i as f64 / 899.0).abs() <= 1.0 / w as f64 + 0.002 && (y - j as f64 / 39.0).abs() <= 1.0 / h as f64 + 0.02, "{w} x {h}: {x} {y}");
        near(&p["highest"], 50.0, 1e-6);
    }
    near(&ask(&mut e, "picture", json!({ "run": r["id"], "width": 1, "height": 1 }))["highest"], 50.0, 1e-6);
    let part = ask(&mut e, "picture", json!({ "run": r["id"], "width": 50, "height": 20, "from_min": 1.0, "to_min": 2.0 }));
    near(&part["highest"], 1.0, 1e-6);
    for bad in [json!({ "width": 0, "height": 5 }), json!({ "width": 5000, "height": 5 }), json!({ "width": 5, "height": 5, "from_min": 3, "to_min": 2 }), json!({ "width": 5, "height": 5, "colour": 1 })] {
        let mut p = bad.clone();
        p["run"] = r["id"].clone();
        assert!(e.call("picture", p, &[]).is_err(), "{bad}");
    }
}

/// The spectra and the traces of one run come in several files, in any order.
#[test]
fn spectra_join_the_traces_they_belong_to() {
    let trace: String = (0..640).map(|i| format!("{:.3},{}\n", i as f64 * 0.01, i % 7)).collect();
    let trace = format!("min,mAU\n{trace}");
    for turned in [false, true] {
        let mut e = Engine::default();
        let list: [(&str, &[u8]); 2] = [("DAD1A.csv", trace.as_bytes()), ("DAD1.UV", PAIR)];
        let (a, b) = if turned { (list[1], list[0]) } else { (list[0], list[1]) };
        let r = open(&mut e, a.0, a.1);
        let r = e.call("open", json!({ "name": b.0, "join": r["id"] }), b.1).unwrap();
        assert_eq!(r["spectra"]["times"], 380);
        assert_eq!(r["signals"].as_array().unwrap().len(), 1, "the stand-in trace is gone");
        assert!(r["signals"][0]["band"].is_null());
        assert!(!r["notes"].to_string().contains("only spectra"));
    }
}

#[test]
fn a_blank_has_to_match() {
    let mut e = Engine::default();
    let id = open(&mut e, "a.uv", PAIR)["id"].clone();
    let head = (0..30).map(|j| (300 + j).to_string()).collect::<Vec<_>>().join(",");
    let body: String = (0..50).map(|i| format!("{},{}\n", i as f64 * 0.1, vec!["1"; 30].join(","))).collect();
    let other = open(&mut e, "other.csv", format!("min,{head}\n{body}").as_bytes())["id"].clone();
    assert!(e.call("evenness", json!({ "run": id, "blank": other }), &[]).unwrap_err().contains("other wavelengths"));
    let plain = open(&mut e, "plain.csv", (0..50).map(|i| format!("{i},1\n")).collect::<String>().as_bytes())["id"].clone();
    assert!(e.call("evenness", json!({ "run": id, "blank": plain }), &[]).unwrap_err().contains("holds no spectra"));
    assert!(e.call("spectrum", json!({ "run": plain, "at_min": 1 }), &[]).unwrap_err().contains("holds no spectra"));
}

/// Files that were cut short or tampered with give an error in words. They never stop the program.
#[test]
fn damaged_files_are_refused() {
    let mut e = Engine::default();
    for n in (0..PAIR.len()).step_by(97).chain([4, 0x107, 0x11A, 0xC0D, 4608, 4630, PAIR.len() - 1]) {
        assert!(e.call("open", json!({ "name": "cut.uv" }), &PAIR[..n]).is_err(), "cut at {n}");
    }
    let with = |at: usize, new: &[u8]| {
        let mut b = PAIR.to_vec();
        b[at..at + new.len()].copy_from_slice(new);
        b
    };
    let bad = [
        ("a huge count", with(0x116, &u32::MAX.to_be_bytes())),
        ("no spectra", with(0x116, &0u32.to_be_bytes())),
        ("one spectrum", with(0x116, &1u32.to_be_bytes())),
        ("block zero", with(0x108, &0u32.to_be_bytes())),
        ("a far block", with(0x108, &u32::MAX.to_be_bytes())),
        ("an end past the file", with(0x104, &u32::MAX.to_be_bytes())),
        ("a scale that is no number", with(0xC0D, &f64::NAN.to_be_bytes())),
        ("a scale of zero", with(0xC0D, &0f64.to_be_bytes())),
        ("a scale without end", with(0xC0D, &1e300f64.to_be_bytes())),
        ("a step of zero", with(4608 + 12, &0u16.to_le_bytes())),
        ("wavelengths backwards", with(4608 + 10, &0u16.to_le_bytes())),
        ("a record of no size", with(4608 + 2, &0u16.to_le_bytes())),
        ("a record too long", with(4608 + 2, &u16::MAX.to_le_bytes())),
        ("another kind of record", with(4608, &99u16.to_le_bytes())),
        ("a time that goes back", with(4608 + 4, &u32::MAX.to_le_bytes())),
    ];
    for (what, b) in bad {
        assert!(e.call("open", json!({ "name": "bad.uv" }), &b).is_err(), "{what}");
    }
    // Every byte of the first two records turned over, one at a time.
    for at in 4608..4608 + 180 {
        let _ = e.call("open", json!({ "name": "odd.uv" }), &with(at, &[!PAIR[at]]));
    }
    let id = open(&mut e, "a.uv", PAIR)["id"].clone();
    for (op, p) in [("spectrum", json!({ "at_min": null })), ("spectrum", json!({ "at_min": 1, "between": [2, 1] })), ("evenness", json!({ "peaks": [{ "start_min": 3, "retention_min": 2, "end_min": 1 }] })), ("evenness", json!({ "peaks": 5 })), ("band", json!({ "nm": "red" }))] {
        let mut p = p;
        p["run"] = id.clone();
        assert!(e.call(op, p.clone(), &[]).is_err(), "{op} {p}");
    }
}

/// An archive as OpenLab writes it, without packing.
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let crc = |b: &[u8]| !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    let (mut out, mut list) = (vec![], vec![]);
    for (name, b) in files {
        let at = out.len() as u32;
        let mut common = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        common.extend(crc(b).to_le_bytes());
        common.extend((b.len() as u32).to_le_bytes());
        common.extend((b.len() as u32).to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(b);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&common);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

#[test]
fn spectra_in_an_archive_need_both_scales() {
    // 40 spectra of 12 wavelengths, stored whole as OpenLab does.
    let mut b = PAIR[..4608].to_vec();
    for i in 0..40u32 {
        for w in [70u16, 22 + 12 * 8] {
            b.extend(w.to_le_bytes());
        }
        b.extend((i * 400).to_le_bytes());
        for w in [4000u16, 4440, 40] {
            b.extend(w.to_le_bytes());
        }
        b.extend([0; 8]);
        (0..12).for_each(|j| b.extend(((i * 100 + j) as f64 * 1000.0).to_le_bytes()));
    }
    let end = b.len() as u32;
    b[0x104..0x108].copy_from_slice(&end.to_be_bytes());
    b[0x116..0x11A].copy_from_slice(&40u32.to_be_bytes());
    let about = |scale: &str| format!("<InjectionInfo><Signal><TraceId>abc</TraceId><Units>mAU</Units>{scale}</Signal></InjectionInfo>").into_bytes();
    let mut e = Engine::default();
    let good = zip(&[("injection.acmd", about("<ScaleFactor>0.5</ScaleFactor>")), ("abc.UV", b.clone())]);
    let r = open(&mut e, "one.dx", &good);
    let h = ask(&mut e, "highest", json!({ "run": r["id"] }));
    // 3,911,000 stored, times 0.001 in the file and 0.5 in the archive.
    near(&h["highest"], 1955.5, 0.01);
    assert_eq!((h["spectra"].as_u64(), h["wavelengths"].as_u64(), h["highest_nm"].as_f64()), (Some(40), Some(12), Some(222.0)));
    let silent = zip(&[("injection.acmd", about("")), ("abc.UV", b)]);
    assert!(e.call("open", json!({ "name": "two.dx" }), &silent).unwrap_err().contains("scaled"));
    for n in (0..good.len()).step_by(41) {
        let _ = e.call("open", json!({ "name": "cut.dx" }), &good[..n]);
    }
}

#[test]
fn the_demo_hides_one_pair() {
    let mut e = Engine::default();
    let d = ask(&mut e, "demo", Value::Null);
    let mut caught = vec![];
    for r in d["runs"].as_array().unwrap() {
        let id = &r["run"]["id"];
        let found = ask(&mut e, "process", json!({ "method": {}, "runs": [{ "id": id }] }));
        let spans: Vec<Value> = found["runs"][0]["peaks"].as_array().unwrap().iter().map(|p| json!({ "start_min": p["start_min"], "retention_min": p["retention_min"], "end_min": p["end_min"] })).collect();
        let v = ask(&mut e, "evenness", json!({ "run": id, "peaks": spans, "short": true }));
        for p in v["peaks"].as_array().unwrap().iter().filter(|p| p["word"] == "Mixed" || p["word"] == "Uneven") {
            caught.push((r["run"]["sample"].as_str().unwrap().to_string(), p["word"].clone(), p["at_min"].as_f64().unwrap()));
        }
    }
    assert_eq!(caught.len(), 1, "{caught:?}");
    assert_eq!((caught[0].0.as_str(), &caught[0].1), ("Green tea", &json!("Mixed")));
    assert!((caught[0].2 - 6.02).abs() < 0.03);
}
