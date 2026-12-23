//! From peaks to amounts and checks: whatever is in doubt has to show.
use isocratic_core::engine::Engine;
use serde_json::{json, Value};

/// A run with bells of (time, height, standard deviation), 5 points a second for 10 minutes.
fn run(e: &mut Engine, name: &str, peaks: &[(f64, f64, f64)]) -> Value {
    let mut r = 5u64;
    let mut text = String::from("Time (min),mAU\n");
    for i in 0..3000 {
        let t = i as f64 / 300.0;
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let y: f64 = peaks.iter().map(|(c, h, s)| h * (-0.5 * ((t - c) / s).powi(2)).exp()).sum();
        text += &format!("{t:.6},{:.5}\n", y + ((r >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.04);
    }
    e.call("open", json!({ "name": name }), text.as_bytes()).unwrap()["id"].clone()
}

const S: f64 = 0.05;

/// Standards of 1, 2, 5 and 10 with A at 3 min and B at 6 min, and one more run.
fn sequence(more: &[(f64, f64, f64)]) -> (Engine, Value) {
    let mut e = Engine::default();
    let mut runs = vec![];
    for a in [1.0, 2.0, 5.0, 10.0] {
        let id = run(&mut e, &format!("std{a}.csv"), &[(3.0, 10.0 * a, S), (6.0, 20.0 * a, S)]);
        runs.push(json!({ "id": id, "role": "standard", "amount": a }));
    }
    let id = run(&mut e, "tea.csv", more);
    runs.push(json!({ "id": id, "role": "unknown" }));
    let method = json!({ "compounds": [{ "name": "A", "retention_min": 3.0 }, { "name": "B", "retention_min": 6.0 }] });
    (e, json!({ "method": method, "runs": runs }))
}

fn process(e: &mut Engine, p: &Value) -> Value {
    e.call("process", p.clone(), &[]).unwrap()
}

fn close(v: &Value, want: f64, part: f64) {
    let got = v.as_f64().unwrap_or_else(|| panic!("no number, should be {want}"));
    assert!((got / want - 1.0).abs() < part, "{got}, should be {want}");
}

#[test]
fn amounts_come_back() {
    let (mut e, p) = sequence(&[(3.0, 40.0, S), (6.0, 60.0, S)]);
    let out = process(&mut e, &p);
    close(&out["runs"][4]["amounts"][0]["amount"], 4.0, 0.01);
    close(&out["runs"][4]["amounts"][1]["amount"], 3.0, 0.01);
    assert_eq!(out["runs"][4]["amounts"][0]["flags"], json!([]));
    assert_eq!(out["failed"], 0, "{:?}", out["runs"]);
}

#[test]
fn doubts_travel_with_the_amount() {
    // Something is hidden under A, and B stands on its neighbour's side.
    let (mut e, p) = sequence(&[(3.0, 40.0, S), (3.06, 30.0, S * 1.6), (6.0, 60.0, S), (6.14, 50.0, S)]);
    let out = process(&mut e, &p);
    for c in [0, 1] {
        assert_ne!(out["runs"][4]["amounts"][c]["flags"], json!([]), "{}", out["runs"][4]["amounts"][c]);
    }
}

#[test]
fn a_peak_that_cannot_be_measured_fails_its_checks() {
    let mut e = Engine::default();
    // So close that no width can be read at the valley.
    let id = run(&mut e, "check.csv", &[(3.0, 40.0, S), (3.13, 40.0, S)]);
    let method = json!({ "integration": { "overlap": "drop" }, "compounds": [{ "name": "A", "retention_min": 3.0, "window_min": 0.05 }] });
    let out = process(&mut e, &json!({ "method": method, "runs": [{ "id": id, "role": "check" }] }));
    let checks = out["runs"][0]["checks"].as_array().unwrap();
    let res = checks.iter().find(|c| c["check"] == "Resolution").expect("resolution is tested");
    assert_eq!(res["pass"], false, "{checks:?}");
}

#[test]
fn resolution_counts_towards_both_neighbours() {
    let mut e = Engine::default();
    let id = run(&mut e, "check.csv", &[(3.0, 40.0, S), (3.2, 40.0, S), (8.0, 40.0, S)]);
    let method = json!({ "compounds": [{ "name": "A", "retention_min": 3.0, "window_min": 0.05 }] });
    let out = process(&mut e, &json!({ "method": method, "runs": [{ "id": id, "role": "check" }] }));
    let res = out["runs"][0]["checks"].as_array().unwrap().iter().find(|c| c["check"] == "Resolution").cloned().expect("the first peak has a neighbour too");
    close(&res["value"], 1.0, 0.06);
    assert_eq!(res["pass"], false);
}

#[test]
fn a_zero_standard_does_not_spoil_the_curve() {
    let (mut e, mut p) = sequence(&[(3.0, 40.0, S), (6.0, 60.0, S)]);
    let id = run(&mut e, "zero.csv", &[(3.0, 0.8, S)]);
    p["runs"].as_array_mut().unwrap().push(json!({ "id": id, "role": "standard", "amount": 0.0 }));
    let out = process(&mut e, &p);
    close(&out["runs"][4]["amounts"][0]["amount"], 4.0, 0.01);
    assert!(out["curves"][0]["notes"][0].as_str().unwrap().contains("amount 0"));
    p["method"]["calibration"] = json!({ "weight": "none" });
    let out = process(&mut e, &p);
    assert_eq!(out["curves"][0]["notes"], json!([]));
    assert_eq!(out["curves"][0]["fit"]["low"], 0.0);
}

#[test]
fn a_response_above_the_top_of_a_curve_has_no_amount() {
    use isocratic_core::calibrate::*;
    let f = fit(&[(1.0, 9.0), (2.0, 16.0), (3.0, 21.0), (4.0, 24.0)], Curve::Quadratic, Weight::None).unwrap();
    assert!((f.amount(21.0).unwrap() - 3.0).abs() < 1e-9 && f.amount(30.0).is_none() && !f.turns());
    // Falling at first, so the usual form of the root would give the wrong one.
    let f = fit(&[(1.0, 1.0), (2.0, 2.0), (3.0, 5.0), (4.0, 10.0)], Curve::Quadratic, Weight::None).unwrap();
    assert!((f.amount(5.0).unwrap() - 3.0).abs() < 1e-9);
    assert!(fit(&[(1.0, 9.0), (2.0, 5.0), (3.0, 1.0)], Curve::Linear, Weight::None).is_err());
}

#[test]
fn each_compound_can_have_its_own_amount() {
    let (mut e, mut p) = sequence(&[(3.0, 40.0, S), (6.0, 60.0, S)]);
    for r in p["runs"].as_array_mut().unwrap().iter_mut().take(4) {
        r["amounts"] = json!({ "B": r["amount"].as_f64().unwrap() * 100.0 });
    }
    p["runs"][4]["dilution"] = json!(5.0);
    let out = process(&mut e, &p);
    close(&out["runs"][4]["amounts"][0]["amount"], 20.0, 0.01);
    close(&out["runs"][4]["amounts"][1]["amount"], 1500.0, 0.01);
}

#[test]
fn an_internal_standard_takes_out_what_the_injector_did() {
    // The sample went in at 70% of the volume. B was added to every run in the same amount.
    let mut e = Engine::default();
    let mut runs: Vec<Value> = [1.0, 2.0, 5.0, 10.0].iter().map(|a| { let id = run(&mut e, &format!("std{a}.csv"), &[(3.0, 10.0 * a, S), (6.0, 50.0, S)]); json!({ "id": id, "role": "standard", "amount": a }) }).collect();
    let short = run(&mut e, "tea.csv", &[(3.0, 28.0, S), (6.0, 35.0, S)]);
    let lost = run(&mut e, "lost.csv", &[(3.0, 28.0, S)]);
    runs.extend([json!({ "id": short }), json!({ "id": lost })]);
    let method = json!({ "calibration": { "internal": "B" }, "compounds": [{ "name": "A", "retention_min": 3.0 }, { "name": "B", "retention_min": 6.0 }] });
    let out = process(&mut e, &json!({ "method": method, "runs": runs }));
    close(&out["runs"][4]["amounts"][0]["amount"], 4.0, 0.01);
    assert_eq!(out["runs"][4]["amounts"][1]["note"], "internal standard");
    assert_eq!(out["runs"][5]["amounts"][0]["amount"], Value::Null);
    assert_eq!(out["runs"][5]["amounts"][0]["note"], "internal standard not found");
}

#[test]
fn repeats_get_a_mean_and_a_spread() {
    let mut e = Engine::default();
    let runs: Vec<Value> = [98.0, 100.0, 102.0].iter().map(|h| json!({ "id": run(&mut e, "tea.csv", &[(3.0, *h, S)]) })).collect();
    let mut p = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }] }, "runs": runs });
    let out = process(&mut e, &p);
    assert_eq!(out["repeats"][0]["count"], 3);
    close(&out["repeats"][0]["rsd_percent"], 2.0, 0.02);
    assert_eq!(out["repeats"][0]["pass"], Value::Null);
    p["method"]["limits"] = json!({ "max_rsd_percent": 1.0 });
    assert_eq!(process(&mut e, &p)["repeats"][0]["pass"], false);
}

#[test]
fn a_new_name_groups_repeats() {
    let (mut e, mut p) = sequence(&[(3.0, 40.0, S), (6.0, 60.0, S)]);
    let id = run(&mut e, "tea-again.csv", &[(3.0, 42.0, S), (6.0, 60.0, S)]);
    p["runs"].as_array_mut().unwrap().push(json!({ "id": id, "role": "unknown" }));
    assert_eq!(process(&mut e, &p)["repeats"], json!([]), "the files call them two samples");
    (p["runs"][4]["sample"], p["runs"][5]["sample"]) = (json!("Tea"), json!("tea "));
    let out = process(&mut e, &p);
    assert_eq!(out["runs"][4]["sample"], "Tea");
    assert_eq!(out["repeats"][0]["count"], 2, "{}", out["repeats"]);
    close(&out["repeats"][0]["mean"], 4.1, 0.01);
}

#[test]
fn slips_of_the_pen_are_refused() {
    let (mut e, p) = sequence(&[(3.0, 40.0, S)]);
    let mut wrong = |change: &dyn Fn(&mut Value), says: &str| {
        let mut q = p.clone();
        change(&mut q);
        let said = e.call("process", q, &[]).expect_err(says);
        assert!(said.contains(says), "{said}");
    };
    wrong(&|q| q["runs"][0]["rolle"] = json!("standard"), "rolle");
    wrong(&|q| q["runs"][0]["role"] = json!("standrad"), "standrad");
    wrong(&|q| q["runs"][0]["amount"] = json!(-1), "below zero");
    wrong(&|q| q["runs"][0]["signal"] = json!(-1), "has no signal");
    wrong(&|q| q["runs"][0]["signal"] = json!("DAD9"), "It has 0 (");
    wrong(&|q| q["runs"][4]["dilution"] = json!(0), "dilution");
    wrong(&|q| q["method"]["integration"] = json!({ "peak_widht_min": 0.1 }), "peak_widht_min");
    wrong(&|q| q["method"]["integration"] = json!({ "from_min": 5, "to_min": 2 }), "window ends");
    wrong(&|q| q["method"]["limits"] = json!({ "min_resolutoin": 2 }), "min_resolutoin");
    wrong(&|q| q["method"]["calibration"] = json!({ "internal": "C" }), "internal standard C");
    wrong(&|q| q["method"]["compounds"][1]["name"] = json!("A"), "Two compounds");
    // A signal can be asked for by its name.
    let mut q = p.clone();
    q["runs"][4]["signal"] = json!("mAU");
    let names = e.call("process", q, &[]);
    assert!(names.is_ok() || names.as_ref().unwrap_err().contains("It has"), "{names:?}");
}

/// Three compounds in a method made at 3, 5 and 8 min, and one run where all come elsewhere.
fn moved(peaks: &[(f64, f64, f64)], fixed: bool) -> Value {
    let mut e = Engine::default();
    let id = run(&mut e, "late.csv", peaks);
    let list: Vec<Value> = [("A", 3.0), ("B", 5.0), ("C", 8.0)].iter().map(|(n, t)| json!({ "name": n, "retention_min": t, "window_min": 0.15 })).collect();
    process(&mut e, &json!({ "method": { "compounds": list, "fixed_windows": fixed }, "runs": [{ "id": id }] }))["runs"][0].clone()
}

fn times(r: &Value) -> Vec<Option<f64>> {
    r["amounts"].as_array().unwrap().iter().map(|a| a["peak"].as_u64().and_then(|k| r["peaks"][k as usize]["retention_min"].as_f64()).map(|t| (t * 100.0).round() / 100.0)).collect()
}

#[test]
fn windows_follow_a_run_that_came_late() {
    // All 0.24 min late, with a trace of something else where A and B used to be.
    let late = [(3.24, 50.0, S), (5.24, 80.0, S), (8.24, 20.0, S), (2.92, 0.5, S), (4.9, 0.4, S)];
    let r = moved(&late, false);
    assert_eq!(times(&r), [Some(3.24), Some(5.24), Some(8.24)]);
    assert!(r["notes"][0].as_str().unwrap().contains("0.24 min later"), "{}", r["notes"]);
    let r = moved(&late, true);
    assert_eq!(times(&r), [Some(2.92), Some(4.9), None], "fixed windows stay where the method puts them");
    assert_eq!(r["notes"], json!([]));
    // A faster pump moves later peaks further.
    let r = moved(&[(2.91, 50.0, S), (4.85, 80.0, S), (7.76, 20.0, S)], false);
    assert_eq!(times(&r), [Some(2.91), Some(4.85), Some(7.76)]);
}

#[test]
fn one_stranger_moves_no_window() {
    // A small peak beside a large unnamed one is still the one that was named, and it is said.
    let r = moved(&[(3.0, 1.0, 0.03), (3.13, 60.0, 0.03), (5.0, 80.0, S), (8.0, 20.0, S)], false);
    assert_eq!(times(&r), [Some(3.0), Some(5.0), Some(8.0)]);
    let flags = r["amounts"][0]["flags"].to_string();
    assert!(flags.contains("times as large lies in the same time window, at 3.13"), "{flags}");
    assert_eq!(r["amounts"][1]["flags"], json!([]));
    // Two compounds that are missing stay missing.
    assert_eq!(times(&moved(&[(3.3, 50.0, S), (8.0, 20.0, S)], false)), [None, None, Some(8.0)]);
}

#[test]
fn a_project_hands_back_the_peaks_the_instrument_found() {
    let mut e = Engine::default();
    let id = run(&mut e, "a.csv", &[(3.0, 10.0, S)]);
    let peak = json!({ "number": 1, "retention_min": 3.0, "kind": "BB", "width_min": 0.12, "area": 1.25, "height": 10.0, "area_percent": 100.0 });
    let back = e.call("report", json!({ "run": id, "vendor": [[peak]] }), &[]).unwrap();
    assert_eq!(back["vendor"][0][0]["area"], 1.25);
    let said = e.call("compare", json!({ "run": id }), &[]).unwrap();
    close(&said["signals"][0]["rows"][0]["our_area"], 60.0 * 10.0 * S * (2.0 * std::f64::consts::PI).sqrt(), 0.01);
    assert!(e.call("report", json!({ "run": id, "vendor": [[], []] }), &[]).is_err(), "one table for each signal");
}
