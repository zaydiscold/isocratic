use isocratic_core::{integrate::*, io::*, model::Signal};

fn trace(peaks: &[(f64, f64, f64)], drift: f64) -> Signal {
    // Repeatable pseudo-random noise, about 0.01 units.
    let mut r = 1u64;
    let values = (0..6000)
        .map(|i| {
            let t = i as f64 * 0.005;
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let e = ((r >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.035;
            5.0 + drift * t + e + peaks.iter().map(|(c, h, w)| h * (-0.5 * ((t - c) / w).powi(2)).exp()).sum::<f64>()
        })
        .collect();
    Signal { name: "test".into(), units: "mAU".into(), start_min: 0.0, step_min: 0.005, values, ..Signal::default() }
}
fn exact(h: f64, w: f64) -> f64 {
    h * w * 60.0 * (2.0 * std::f64::consts::PI).sqrt()
}

#[test]
fn separate_gaussians_match_their_exact_area() {
    let want = [(6.0, 100.0, 0.1), (12.0, 10.0, 0.12), (20.0, 400.0, 0.15)];
    let got = find(&trace(&want, 0.02), &Settings::default()).peaks;
    assert_eq!(got.len(), 3, "{got:#?}");
    for (p, (c, h, w)) in got.iter().zip(want) {
        assert!((p.retention_min - c).abs() < 0.01, "{p:?}");
        assert!((p.area / exact(h, w) - 1.0).abs() < 0.01, "{p:?} want {}", exact(h, w));
        assert!((p.width_half_min.unwrap() / (2.354_82 * w) - 1.0).abs() < 0.02, "{p:?}");
        assert_eq!(p.kind, "BB");
    }
}

#[test]
fn touching_peaks_share_a_baseline_and_keep_the_total() {
    let set = Settings { overlap: Overlap::Drop, ..Settings::default() };
    let got = find(&trace(&[(10.0, 50.0, 0.1), (10.45, 50.0, 0.1)], 0.0), &set).peaks;
    assert_eq!(got.iter().map(|p| p.kind.as_str()).collect::<Vec<_>>(), ["BV", "VB"]);
    let total: f64 = got.iter().map(|p| p.area).sum();
    assert!((total / (2.0 * exact(50.0, 0.1)) - 1.0).abs() < 0.01, "{total}");
}

#[test]
fn a_blank_has_no_peaks() {
    assert!(find(&trace(&[], 0.05), &Settings::default()).peaks.is_empty());
}

#[test]
fn bad_files_are_refused() {
    assert!(matches!(chemstation::read_ch(b"hello"), Err(ReadError::NotThisFormat(_))));
    assert!(matches!(chemstation::read_ch(b"\x03130"), Err(ReadError::Damaged(_))));
    let mut b = vec![0u8; 8192];
    b[..4].copy_from_slice(b"\x03130");
    assert!(matches!(chemstation::read_ch(&b), Err(ReadError::Damaged(_))));
}

use isocratic_core::{calibrate::*, engine::Engine};
use serde_json::{json, Value};

#[test]
fn a_gaussian_has_textbook_shape_measures() {
    let p = &analyse(&trace(&[(10.0, 200.0, 0.1), (11.0, 200.0, 0.1)], 0.0), &Settings::default(), &[], Some(2.0));
    let q = &p[1];
    assert!((q.tailing.unwrap() - 1.0).abs() < 0.03, "{q:?}");
    assert!((q.asymmetry.unwrap() - 1.0).abs() < 0.03);
    assert!((q.plates.unwrap() / (11.0f64 / 0.1).powi(2) - 1.0).abs() < 0.02);
    // Two equal Gaussians one minute apart: 1.18 / (2 x 2.3548 x 0.1).
    assert!((q.resolution.unwrap() - 2.5055).abs() < 0.03);
    assert!((q.retention_factor.unwrap() - 4.5).abs() < 0.01);
}

#[test]
fn hand_edits_replay_and_leave_the_trace_alone() {
    let sig = trace(&[(10.0, 100.0, 0.1)], 0.0);
    let before = sig.values.clone();
    let set = Settings::default();
    let split = analyse(&sig, &set, &[Edit::Split { at_min: 10.0 }], None);
    assert_eq!(split.len(), 2);
    assert!((split[0].area / split[1].area - 1.0).abs() < 0.05);
    let one = analyse(&sig, &set, &[Edit::Split { at_min: 10.0 }, Edit::Set { start_min: 9.4, end_min: 10.6 }], None);
    assert!(one.len() == 1 && one[0].manual && (one[0].area / exact(100.0, 0.1) - 1.0).abs() < 0.01, "{one:?}");
    assert!(analyse(&sig, &set, &[Edit::Remove { start_min: 9.0, end_min: 11.0 }], None).is_empty());
    assert_eq!(before, sig.values);
}

#[test]
fn curves_recover_known_coefficients() {
    let x = [1.0, 2.0, 5.0, 10.0, 50.0, 100.0];
    let line: Vec<_> = x.iter().map(|x| (*x, 3.0 + 7.0 * x)).collect();
    for w in [Weight::None, Weight::X, Weight::X2] {
        let f = fit(&line, Curve::Linear, w).unwrap();
        assert!((f.coefficients[0] - 3.0).abs() < 1e-8 && (f.coefficients[1] - 7.0).abs() < 1e-8, "{f:?}");
        assert!((f.amount(73.0).unwrap() - 10.0).abs() < 1e-8);
    }
    let bend: Vec<_> = x.iter().map(|x| (*x, 1.0 + 9.0 * x - 0.01 * x * x)).collect();
    let f = fit(&bend, Curve::Quadratic, Weight::X).unwrap();
    assert!((f.amount(f.response(42.0)).unwrap() - 42.0).abs() < 1e-6, "{f:?}");
    assert!(fit(&line[..2], Curve::Linear, Weight::None).is_err());
}

#[test]
fn the_demo_gives_back_the_amounts_it_was_made_with() {
    let mut e = Engine::default();
    let d = e.call("demo", Value::Null, &[]).unwrap();
    let runs: Vec<Value> = d["runs"].as_array().unwrap().iter().map(|r| json!({ "id": r["run"]["id"], "role": r["role"], "amount": r["amount"] })).collect();
    let out = e.call("process", json!({ "method": d["method"], "runs": runs }), &[]).unwrap();
    // The last check sample was made 18% low in theophylline, and only that should fail.
    let bad: Vec<&Value> = out["runs"].as_array().unwrap().iter().flat_map(|r| r["checks"].as_array().unwrap()).filter(|c| c["pass"] == false).collect();
    assert!(bad.len() == 1 && bad[0]["compound"] == "Theophylline" && bad[0]["check"] == "Error %", "{bad:?}");
    for c in 0..4 {
        assert!(out["curves"][c]["fit"]["r2"].as_f64().unwrap() > 0.998, "{}", out["curves"][c]);
    }
    let amount = |run: usize, c: usize| out["runs"][run]["amounts"][c]["amount"].as_f64().unwrap_or(0.0);
    for (run, c, want) in [(8, 3, 41.8), (10, 2, 18.7), (11, 2, 38.4), (12, 0, 44.6)] {
        assert!((amount(run, c) / want - 1.0).abs() < 0.03, "run {run} compound {c}: {} want {want}", amount(run, c));
    }
    assert!(out["runs"][0]["amounts"].as_array().unwrap().iter().all(|a| a["peak"].is_null()), "the blank should be clean");
}

#[test]
fn a_changed_audit_entry_is_caught() {
    let mut e = Engine::default();
    let (mut trail, mut last) = (vec![], String::new());
    for n in 0..3 {
        let r = e.call("record", json!({ "previous": last, "entry": { "action": "edit", "n": n } }), &[]).unwrap();
        last = r["hash"].as_str().unwrap().into();
        trail.push(r);
    }
    assert_eq!(e.call("verify", json!({ "trail": trail }), &[]).unwrap()["intact"], true);
    trail[1]["entry"]["n"] = json!(9);
    assert_eq!(e.call("verify", json!({ "trail": trail }), &[]).unwrap()["first_problem"], 1);
}

#[test]
fn a_project_changed_outside_the_app_is_caught() {
    let mut e = Engine::default();
    let mut p = json!({ "method": { "integration": { "peak_width_min": 0.08 } }, "runs": [{ "file": "a.cdf", "sha256": "ab", "role": "standard", "amount": 10, "edits": [], "data": "QQ==", "also": [{ "file": "b.ch", "sha256": "cd", "data": "QQ==" }] }] });
    let sealed = e.call("seal", p.clone(), &[]).unwrap()["contents"].clone();
    let one = e.call("record", json!({ "previous": "", "entry": { "action": "Open file" } }), &[]).unwrap();
    let two = e.call("record", json!({ "previous": one["hash"], "entry": { "action": "Save project", "contents": sealed } }), &[]).unwrap();
    p["trail"] = json!([one, two]);
    let mut check = |p: &Value| e.call("verify", p.clone(), &[]).unwrap();
    assert_eq!(check(&p)["intact"], true);
    let changes: [(&str, fn(&mut Value)); 7] = [
        ("the trail is gone", |p| p["trail"] = json!([])),
        ("the last entry is gone", |p| { p["trail"].as_array_mut().unwrap().pop(); }),
        ("the method", |p| p["method"]["integration"]["peak_width_min"] = json!(0.2)),
        ("an amount", |p| p["runs"][0]["amount"] = json!(999)),
        ("a hand edit", |p| p["runs"][0]["edits"] = json!([{ "kind": "split", "at_min": 3 }])),
        ("a fingerprint is gone", |p| { p["runs"][0].as_object_mut().unwrap().remove("sha256"); }),
        ("a run is gone", |p| p["runs"] = json!([])),
    ];
    for (what, change) in changes {
        let mut q = p.clone();
        change(&mut q);
        assert_eq!(check(&q)["intact"], false, "missed: {what}");
    }
}

/// Hashes in saved projects must stay the same in every build, whatever order the fields come in.
#[test]
fn hashes_do_not_depend_on_field_order() {
    let mut e = Engine::default();
    let mut hash = |t: &str| e.call("record", json!({ "previous": "", "entry": serde_json::from_str::<Value>(t).unwrap() }), &[]).unwrap()["hash"].as_str().unwrap().to_string();
    let want = "e1b9970e8c481623d56a126b1b65c88032e502206acf09b3f89db4ff6ca21cec";
    assert_eq!(hash(r#"{"who":"A","action":"Save","n":0.1}"#), want);
    assert_eq!(hash(r#"{"action":"Save","n":0.1,"who":"A"}"#), want);
}

#[test]
fn text_tables_open_in_the_common_layouts() {
    let mut e = Engine::default();
    let rows = |sep: &str, comma: bool| -> String {
        (0..50).map(|i| format!("{:.2}{sep}{:.1}\n", i as f64 * 0.1, i as f64)).map(|l| if comma { l.replace('.', ",") } else { l }).collect()
    };
    for text in [format!("Time (min),UV (mAU)\n{}", rows(",", false)), format!("junk\nTime\tUV\n{}", rows("\t", false)), format!("Zeit;UV\n{}", rows(";", true))] {
        let r = e.call("open", json!({ "name": "a.csv" }), text.as_bytes()).unwrap();
        assert_eq!(r["signals"][0]["values"][30], 30.0, "{text}");
        assert!((r["signals"][0]["step_min"].as_f64().unwrap() - 0.1).abs() < 1e-9);
    }
    let r = e.call("open", json!({ "name": "s.csv" }), format!("Time (sec),UV\n{}", rows(",", false)).as_bytes()).unwrap();
    assert!((r["signals"][0]["step_min"].as_f64().unwrap() - 0.1 / 60.0).abs() < 1e-12);
    assert!(e.call("open", json!({ "name": "x.bin" }), &[0u8; 64]).is_err());
}

fn open_file(name: &str, bytes: &[u8]) -> Value {
    Engine::default().call("open", json!({ "name": name }), bytes).unwrap()
}

#[test]
fn exported_files_agree_whatever_unit_and_layout_they_use() {
    let a = open_file("seconds.cdf", include_bytes!("fixtures/seconds.cdf"));
    let b = open_file("minutes.cdf", include_bytes!("fixtures/minutes.cdf"));
    assert_eq!(a["sample"], "Invented peak");
    assert_eq!(b["sample"], "minutes");
    let signal = |r: &Value| serde_json::from_value::<Signal>(r["signals"][0].clone()).unwrap();
    for r in [&a, &b] {
        let s = signal(r);
        assert_eq!((s.values.len(), s.units.as_str()), (1200, "uV"));
        let p = &find(&s, &Settings::default()).peaks[0];
        assert!((p.retention_min - 5.0).abs() < 1e-3, "{p:?}");
        // The exact area of the pulse the files were written with.
        assert!((p.area / (50000.0 * 6.0 * (2.0 * std::f64::consts::PI).sqrt()) - 1.0).abs() < 0.005, "{p:?}");
    }
    assert_eq!((a["signals"][0]["vendor"][0]["retention_min"].as_f64(), a["signals"][0]["vendor"][0]["area"].as_f64()), (Some(5.0), Some(752000.0)));
    assert_eq!(a["signals"][0]["vendor"][0]["kind"], "BB");
    assert!(b["signals"][0]["vendor"].is_null());
}

#[test]
fn a_cut_off_export_is_refused_at_every_length() {
    let whole = include_bytes!("fixtures/minutes.cdf");
    for n in (0..whole.len()).step_by(7) {
        assert!(netcdf::read_cdf(&whole[..n]).is_err(), "{n} bytes were accepted");
    }
}

#[test]
fn a_trace_without_noise_keeps_its_peak_to_itself() {
    let values = (0..4000).map(|i| 3.0 + 80.0 * (-0.5 * ((i as f64 * 0.005 - 10.0) / 0.1).powi(2)).exp()).collect();
    let got = find(&Signal { name: "quiet".into(), units: "mAU".into(), start_min: 0.0, step_min: 0.005, values, ..Signal::default() }, &Settings::default()).peaks;
    assert_eq!(got.len(), 1);
    assert!(got[0].start_min > 9.2 && got[0].end_min < 10.8, "{:?}", got[0]);
    assert!((got[0].area / exact(80.0, 0.1) - 1.0).abs() < 0.001, "{:?}", got[0]);
    let flat = Signal { name: "flat".into(), units: "mAU".into(), start_min: 0.0, step_min: 0.005, values: vec![2.0; 4000], ..Signal::default() };
    assert!(find(&flat, &Settings::default()).peaks.is_empty());
}

#[test]
fn a_sequence_on_two_wavelengths_fails_its_checks() {
    let mut e = Engine::default();
    let table = |a: f64, b: f64| {
        let shape = |t: f64, h: f64| h * (-0.5 * ((t - 5.0) / 0.1f64).powi(2)).exp();
        (0..2000).fold("minutes,254 nm,210 nm\n".to_string(), |s, i| { let t = i as f64 * 0.005; s + &format!("{t},{},{}\n", shape(t, a), shape(t, b)) })
    };
    let mut open = |a, b| e.call("open", json!({ "name": "run.csv" }), table(a, b).as_bytes()).unwrap()["id"].clone();
    let (one, two, four, three) = (open(10.0, 90.0), open(20.0, 180.0), open(40.0, 360.0), open(15.0, 135.0));
    let mut run = |signal: usize| {
        let runs = json!([{ "id": one, "role": "standard", "amount": 1.0 }, { "id": two, "role": "standard", "amount": 2.0 }, { "id": four, "role": "standard", "amount": 4.0 }, { "id": three, "role": "unknown", "signal": signal }]);
        e.call("process", json!({ "method": { "compounds": [{ "name": "A", "retention_min": 5.0, "window_min": 0.2 }] }, "runs": runs }), &[]).unwrap()
    };
    let same = run(0);
    assert_eq!(same["problems"], json!([]));
    assert!((same["runs"][3]["amounts"][0]["amount"].as_f64().unwrap() - 1.5).abs() < 0.01, "{same}");
    let mixed = run(1);
    assert_eq!(mixed["problems"][0]["run"], three);
    assert_eq!(mixed["failed"].as_u64().unwrap(), same["failed"].as_u64().unwrap() + 1);
}

#[test]
fn files_of_one_injection_join_into_one_run() {
    let mut e = Engine::default();
    let bytes = include_bytes!("fixtures/seconds.cdf");
    let a = e.call("open", json!({ "name": "a.cdf" }), bytes).unwrap();
    let b = e.call("open", json!({ "name": "b.cdf", "join": a["id"] }), bytes).unwrap();
    assert_eq!((b["id"].clone(), b["signals"].as_array().unwrap().len()), (a["id"].clone(), 2));
    assert_eq!((&b["also"][0]["file"], &b["also"][0]["sha256"]), (&json!("b.cdf"), &a["sha256"]));
    assert!(e.call("open", json!({ "name": "c.cdf", "join": 99 }), bytes).is_err());
}

/// A real run exported by Agilent software, with the peak table that software made. The peak
/// finder was never adjusted to this file. Source and licence: tests/fixtures/README.md.
/// The file holds the instrument's own peak table, with the times between which it drew each baseline.
#[test]
fn a_real_run_agrees_with_the_instrument_software() {
    let run = open_file("agilent_hplc.cdf", include_bytes!("fixtures/agilent_hplc.cdf"));
    let sig: Signal = serde_json::from_value(run["signals"][0].clone()).unwrap();
    // The instrument cuts merged peaks at the valley, so this does too.
    let set = Settings { overlap: Overlap::Drop, ..Settings::default() };
    let ours = analyse(&sig, &set, &[], None);
    let theirs = run["signals"][0]["vendor"].as_array().unwrap();
    assert_eq!(theirs.len(), 8);
    let number = |v: &Value, key: &str| v[key].as_f64().unwrap();
    for v in theirs {
        let (t, area, height) = (number(v, "retention_min"), number(v, "area"), number(v, "height"));
        let p = ours.iter().find(|p| (p.retention_min - t).abs() < 0.02).unwrap_or_else(|| panic!("nothing at {t}"));
        // At 13.32 min the two draw the baseline differently: theirs runs through the valley before
        // the peak, where the trace has not come down yet.
        let limit = if area > 1000.0 { 0.01 } else if t > 13.0 { 0.16 } else { 0.08 };
        assert!((p.area / area - 1.0).abs() < limit, "{t}: {} against {area}", p.area);
        assert!((p.height / height - 1.0).abs() < limit / 2.0, "{t}: {} against {height}", p.height);
    }
    // With the baseline drawn between the same two times, the areas are the same.
    for (t, start_min, end_min) in [(3.27, 3.114, 3.680), (5.54, 3.987, 7.859), (8.79, 8.374, 9.541), (13.32, 12.954, 13.854), (17.17, 16.487, 18.283), (19.63, 18.287, 22.580)] {
        let drawn = analyse(&sig, &set, &[Edit::Set { start_min, end_min }], None);
        let p = drawn.iter().find(|p| p.manual).unwrap();
        let v = theirs.iter().find(|v| (number(v, "retention_min") - t).abs() < 0.02).unwrap();
        assert!((p.area / number(v, "area") - 1.0).abs() < 0.002, "{t}: {} against {}", p.area, v["area"]);
    }
}

/// Cutting a peak by hand must not change what lies under it, on a bent baseline either.
#[test]
fn a_cut_by_hand_keeps_the_area() {
    let bend = |t: f64| 40.0 / (1.0 + (-(t - 10.0) / 1.5).exp());
    let values = (0..6000).map(|i| i as f64 / 300.0).map(|t| bend(t) + 20.0 * (-0.5 * ((t - 9.0) / 0.1f64).powi(2)).exp()).collect();
    let sig = Signal { name: "x".into(), units: "mAU".into(), start_min: 0.0, step_min: 1.0 / 300.0, values, ..Signal::default() };
    let whole = analyse(&sig, &Settings::default(), &[], None);
    let cut = analyse(&sig, &Settings::default(), &[Edit::Split { at_min: 9.05 }], None);
    assert!(whole[0].baseline_curve.is_some() && cut.len() == 2);
    let total: f64 = cut.iter().map(|p| p.area).sum();
    assert!((total / whole[0].area - 1.0).abs() < 0.002, "{total} against {}", whole[0].area);
}

/// A small peak on the tail of a big one. The cut gives it some of the big one's tail; the fit does not.
#[test]
fn fitted_curves_beat_the_cut_on_merged_peaks() {
    use isocratic_core::{fit::Curve, integrate::{analyse, Overlap, Settings}, model::Signal};
    let truth = [Curve { area: 20.0, centre: 5.0, sigma: 0.05, tau: 0.05 }, Curve { area: 0.8, centre: 5.33, sigma: 0.05, tau: 0.03 }];
    let mut seed = 7u64;
    let mut wobble = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.05
    };
    let values = (0..6000).map(|i| 1.0 + truth.iter().map(|c| c.at(i as f64 / 600.0)).sum::<f64>() + wobble()).collect();
    let sig = Signal { name: "x".into(), units: "mAU".into(), start_min: 0.0, step_min: 1.0 / 600.0, values, ..Signal::default() };
    let error = |overlap| {
        let peaks = analyse(&sig, &Settings { overlap, ..Settings::default() }, &[], None);
        assert_eq!(peaks.len(), 2);
        (peaks[1].area / (truth[1].area * 60.0) - 1.0).abs()
    };
    let (cut, fit) = (error(Overlap::Drop), error(Overlap::Fit));
    assert!(fit < 0.01 && cut > 5.0 * fit, "cut {cut}, fit {fit}");
}
