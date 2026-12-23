//! How steady a result is, what moves it and why it is what it is. Expected numbers are added up
//! here from the text the engine was given, or follow from how the runs were made.
use isocratic_core::engine::Engine;
use serde_json::{json, Value};

/// A run as text: bells of (time, height, standard deviation) on a sloping floor, 5 points a second.
fn text(peaks: &[(f64, f64, f64)], noise: f64, seed: u64) -> String {
    let (mut r, mut t) = (seed | 1, String::from("Time (min),DAD (mAU)\n"));
    for i in 0..3000 {
        let x = i as f64 / 300.0;
        let mut dice = || { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r >> 11) as f64 / (1u64 << 53) as f64 };
        let n = (0..12).map(|_| dice()).sum::<f64>() - 6.0;
        let y: f64 = peaks.iter().map(|(c, h, s)| h * (-0.5 * ((x - c) / s).powi(2)).exp()).sum();
        t += &format!("{x:.6},{:.6}\n", 2.0 + 0.1 * x + y + noise * n);
    }
    t
}
fn open(e: &mut Engine, name: &str, t: &str) -> Value {
    e.call("open", json!({ "name": name }), t.as_bytes()).unwrap()["id"].clone()
}
const S: f64 = 0.05;

/// Standards that say `labels` and hold `real`, of A at 3 min and B at 6 min. The sample holds 20 and 40, diluted 5 times.
fn sequence(labels: &[f64], real: &[f64]) -> (Engine, Value, Value) {
    let mut e = Engine::default();
    let of = |a: f64, b: f64| [(3.0, 10.0 * a, S), (6.0, 4.0 * b, 1.4 * S)];
    let mut runs: Vec<Value> = labels.iter().zip(real).enumerate().map(|(i, (l, r))| {
        let id = open(&mut e, &format!("Standard {l}.csv"), &text(&of(*r, *r), 0.01, 11 + i as u64));
        json!({ "id": id, "role": "standard", "amount": l })
    }).collect();
    let id = open(&mut e, "Tea.csv", &text(&of(20.0, 40.0), 0.01, 99));
    runs.push(json!({ "id": id, "role": "unknown", "dilution": 5 }));
    (e, json!({ "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }, { "name": "B", "retention_min": 6.0 }], "calibration": { "unit": "mg/L" } }, "runs": runs }), id)
}
fn with(p: &Value, more: Value) -> Value {
    let mut p = p.clone();
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    p
}
fn close(got: &Value, want: f64, part: f64) {
    let v = got.as_f64().unwrap_or_else(|| panic!("no number, should be {want}"));
    assert!((v / want - 1.0).abs() <= part, "{v}, should be {want}");
}
/// The number after the last equals sign, read the way a person would.
fn answer(step: &Value) -> f64 {
    let t = step["sum"].as_str().unwrap().rsplit(" = ").next().unwrap().split(' ').next().unwrap().replace('−', "-");
    t.parse().unwrap()
}
fn way<'a>(v: &'a Value, what: &str) -> &'a Value {
    v["moves"]["ways"].as_array().unwrap().iter().find(|w| w["what"].as_str().unwrap().starts_with(what)).unwrap_or_else(|| panic!("no way called {what}: {}", v["moves"]))
}

#[test]
fn a_person_can_add_the_area_up_again() {
    let mut e = Engine::default();
    let t = text(&[(4.0, 50.0, S)], 0.02, 3);
    let id = open(&mut e, "one.csv", &t);
    let v = e.call("explain", json!({ "runs": [{ "id": id }], "run": id, "peak": 0, "points": true }), &[]).unwrap();
    let list = v["points"].as_array().unwrap();
    // The points come from the file, not from the engine.
    let file: Vec<(f64, f64)> = t.lines().skip(1).map(|l| { let (a, b) = l.split_once(',').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) }).collect();
    let first = file.iter().position(|p| (p.0 - list[0][0].as_f64().unwrap()).abs() < 1e-4).unwrap();
    let (l, r) = (list[0][2].as_f64().unwrap(), list[list.len() - 1][2].as_f64().unwrap());
    let n = list.len();
    let above: Vec<f64> = (0..n).map(|i| file[first + i].1 - (l + (r - l) * i as f64 / (n - 1) as f64)).collect();
    let area: f64 = above.windows(2).map(|w| (w[0] + w[1]) / 2.0 / 300.0 * 60.0).sum();
    close(&v["value"], area, 1e-6);
    assert!((answer(&v["steps"][2]) / area - 1.0).abs() < 1e-6, "{}", v["steps"][2]);
    // 50 high and 0.05 wide: height × width × √(2π) × 60.
    close(&v["value"], 50.0 * S * (2.0 * std::f64::consts::PI).sqrt() * 60.0, 0.003);
    assert_eq!((&v["steadiness"]["steady"], &v["agrees"], &v["of"], &v["unit"]), (&json!("steady"), &json!(true), &json!("area"), &json!("mAU·s")));
}

#[test]
fn the_sums_lead_to_the_amount() {
    let (mut e, p, id) = sequence(&[5.0, 10.0, 25.0, 50.0, 100.0], &[5.0, 10.0, 25.0, 50.0, 100.0]);
    let whole = e.call("process", p.clone(), &[]).unwrap();
    let v = e.call("explain", with(&p, json!({ "run": id, "compound": "B" })), &[]).unwrap();
    // Forty in the vial, diluted five times.
    close(&v["value"], 200.0, 0.002);
    assert_eq!(v["value"], whole["runs"][5]["amounts"][1]["amount"]);
    let steps = v["steps"].as_array().unwrap();
    assert_eq!(steps.iter().map(|s| s["title"].as_str().unwrap()).collect::<Vec<_>>(), ["The points", "The baseline", "Area", "Calibration curve", "Amount", "Dilution"]);
    assert!((answer(&steps[5]) / v["value"].as_f64().unwrap() - 1.0).abs() < 1e-6);
    // The equation by hand, from the printed coefficients.
    let numbers: Vec<f64> = steps[4]["sum"].as_str().unwrap().replace('−', "-").split(|c: char| !(c.is_ascii_digit() || c == '.')).filter_map(|t| t.parse().ok()).collect();
    let minus = steps[4]["sum"].as_str().unwrap().contains("(−");
    let by_hand = (numbers[0] - if minus { -numbers[1] } else { numbers[1] }) / numbers[2] * 5.0;
    close(&v["value"], by_hand, 1e-6);
    assert_eq!(v["standards"].as_array().unwrap().len(), 5);
    assert_eq!(v["label"], Value::Null, "clean standards must not be accused: {}", v["label"]);
}

#[test]
fn every_kind_of_method_can_be_worked_through() {
    let mut e = Engine::default();
    let d = e.call("demo", Value::Null, &[]).unwrap();
    let runs: Vec<Value> = d["runs"].as_array().unwrap().iter().map(|r| json!({ "id": r["run"]["id"], "role": r["role"], "amount": r["amount"], "dilution": if r["role"] == "unknown" { 4.0 } else { 1.0 } })).collect();
    let mut seen = 0;
    for cal in [json!({ "curve": "quadratic", "weight": "1/x2" }), json!({ "curve": "linear_zero", "weight": "none" }), json!({ "height": true }), json!({ "internal": "Catechin" }), json!({})] {
        let mut method = d["method"].clone();
        method["calibration"] = cal;
        let p = json!({ "method": method, "runs": runs });
        let whole = e.call("process", p.clone(), &[]).unwrap();
        for r in whole["runs"].as_array().unwrap() {
            for a in r["amounts"].as_array().unwrap().iter().filter(|a| !a["peak"].is_null()) {
                let v = e.call("explain", with(&p, json!({ "run": r["id"], "compound": a["compound"], "moves": false, "peak_width_min": whole["peak_width_min"], "widening": whole["widening"] })), &[]).unwrap();
                assert_eq!(v["agrees"], true, "{v}");
                assert_eq!(v["label"], Value::Null, "{}", v["label"]);
                if a["amount"].is_number() { assert_eq!(v["value"], a["amount"]); seen += 1 }
            }
        }
    }
    assert!(seen > 150, "{seen}");
}

#[test]
fn an_alternative_is_what_the_engine_gives() {
    let (mut e, p, id) = sequence(&[5.0, 10.0, 25.0, 50.0, 100.0], &[5.0, 10.0, 25.0, 50.0, 100.0]);
    let before = e.call("process", p.clone(), &[]).unwrap();
    let v = e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap();
    let list = v["moves"]["ways"].as_array().unwrap();
    // 2 widths, 4 ends, 5 standards, 2 curves, 2 weights and height.
    assert_eq!(list.len(), 16, "{list:?}");
    let size = |w: &Value| w["change_percent"].as_f64().unwrap().abs();
    assert!(list.windows(2).all(|w| size(&w[0]) >= size(&w[1])));
    let mut q = p.clone();
    q["runs"][2]["skip"] = json!(["A"]);
    let out = e.call("process", q, &[]).unwrap();
    assert_eq!(way(&v, "Without Standard 25")["value"], out["runs"][5]["amounts"][0]["amount"]);
    let mut q = p.clone();
    q["method"]["calibration"]["curve"] = json!("quadratic");
    let out = e.call("process", q, &[]).unwrap();
    assert_eq!(way(&v, "Quadratic")["value"], out["runs"][5]["amounts"][0]["amount"]);
    // Trying things out leaves no trace.
    assert_eq!(e.call("process", p, &[]).unwrap(), before);
}

#[test]
fn a_merged_peak_shows_its_cuts() {
    let mut e = Engine::default();
    let id = open(&mut e, "pair.csv", &text(&[(4.0, 50.0, S), (4.16, 30.0, S)], 0.01, 5));
    let p = json!({ "method": { "integration": { "overlap": "drop" } }, "runs": [{ "id": id }], "run": id, "peak": 1 });
    let v = e.call("explain", p, &[]).unwrap();
    // The curve gives back the true area, 30 × 0.05 × √(2π) × 60.
    close(&way(&v, "Fit curves")["value"], 225.6, 0.01);
    let valley = way(&v, "Baseline up to the valley");
    assert_eq!(valley["counts"], false);
    assert!(valley["change_percent"].as_f64().unwrap() < -5.0, "{valley}");
    let (early, late) = (way(&v, "Cut 0.0"), v["moves"]["ways"].as_array().unwrap().iter().filter(|w| w["kind"] == "cut").count());
    assert_eq!(late, 2);
    assert!(!early["cuts"].as_array().unwrap().is_empty());
    // An earlier cut gives the second peak more.
    for w in v["moves"]["ways"].as_array().unwrap().iter().filter(|w| w["kind"] == "cut") {
        assert_eq!(w["what"].as_str().unwrap().ends_with("earlier"), w["change_percent"].as_f64().unwrap() > 0.0, "{w}");
    }
    let (low, high) = (v["moves"]["low"].as_f64().unwrap(), v["moves"]["high"].as_f64().unwrap());
    assert!(low <= v["value"].as_f64().unwrap() && high >= v["value"].as_f64().unwrap() && low > valley["value"].as_f64().unwrap());
}

#[test]
fn a_wrong_label_is_named_with_its_evidence() {
    // The fourth says 50 and holds 39.
    let (mut e, p, id) = sequence(&[5.0, 10.0, 25.0, 50.0, 100.0], &[5.0, 10.0, 25.0, 39.0, 100.0]);
    for c in ["A", "B"] {
        let v = e.call("explain", with(&p, json!({ "run": id, "compound": c })), &[]).unwrap();
        let l = &v["label"];
        assert_eq!(l["samples"], json!(["Standard 50"]), "{l}");
        assert!((l["implied"][0].as_f64().unwrap() - 39.0).abs() < 0.05, "{l}");
        assert_eq!(l["compounds_that_agree"], 2);
        assert!(l["text"].as_str().unwrap().ends_with("Nothing has been changed or left out."));
        // It is said, not done.
        assert!(v["standards"].as_array().unwrap().iter().all(|s| s["used"] == true));
        assert!(v["curve_moves"].is_string(), "{}", v["moves"]);
    }
}

#[test]
fn two_labels_that_traded_places() {
    let (mut e, p, id) = sequence(&[5.0, 10.0, 50.0, 25.0, 100.0], &[5.0, 10.0, 25.0, 50.0, 100.0]);
    let v = e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap();
    assert_eq!((&v["label"]["swapped"], &v["label"]["samples"]), (&json!(true), &json!(["Standard 50", "Standard 25"])), "{}", v["label"]);
}

#[test]
fn too_few_standards_accuse_nobody() {
    let (mut e, p, id) = sequence(&[5.0, 10.0, 50.0, 100.0], &[5.0, 10.0, 39.0, 100.0]);
    assert_eq!(e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap()["label"], Value::Null);
}

#[test]
fn a_hidden_peak_stays_steady_and_the_limit_is_said() {
    // A fifth of the main peak, at a resolution of 0.5. Nothing in the trace gives it away.
    let mut e = Engine::default();
    let id = open(&mut e, "hidden.csv", &text(&[(4.0, 50.0, S), (4.0 + 0.5 * 4.0 * S, 10.0, S)], 0.01, 5));
    let v = e.call("explain", json!({ "runs": [{ "id": id }], "run": id, "peak": 0 }), &[]).unwrap();
    close(&v["value"], 60.0 * S * (2.0 * std::f64::consts::PI).sqrt() * 60.0, 0.003);
    assert_eq!(v["steadiness"]["steady"], "steady", "{}", v["steadiness"]);
    assert!(v["limits_of_this"].as_str().unwrap().contains("does not rule out a hidden peak"));
}

#[test]
fn the_word_follows_the_spread() {
    let mut e = Engine::default();
    // One clear peak, one in the noise.
    let id = open(&mut e, "two.csv", &text(&[(3.0, 80.0, S), (6.0, 0.55, 2.2 * S)], 0.05, 21));
    let v = e.call("steady", json!({ "runs": [{ "id": id }] }), &[]).unwrap();
    for p in v["runs"][0]["peaks"].as_array().unwrap() {
        let (s, word) = (p["spread_percent"].as_f64(), p["steady"].as_str().unwrap());
        assert!(match s { None => word == "hangs", Some(s) if s >= 5.0 => word == "hangs", Some(s) if s >= 1.0 => word == "moves", _ => word != "hangs" }, "{p}");
        if let (Some(s), Some(l), Some(h)) = (s, p["low"].as_f64(), p["high"].as_f64()) {
            assert!((s - 100.0 * (h - l) / p["value"].as_f64().unwrap()).abs() < 1e-9);
        }
    }
    assert_eq!(v["runs"][0]["peaks"][0]["steady"], "steady");
    assert_ne!(v["runs"][0]["peaks"][1]["steady"], "steady");
}

#[test]
fn hand_edits_are_kept_while_measuring_again() {
    let mut e = Engine::default();
    let id = open(&mut e, "one.csv", &text(&[(4.0, 50.0, S)], 0.01, 5));
    let v = e.call("explain", json!({ "runs": [{ "id": id, "edits": [{ "kind": "set", "start_min": 3.9, "end_min": 4.1 }] }], "run": id, "peak": 0 }), &[]).unwrap();
    // Cut on both sides at two standard deviations, so every width must give that same small area.
    let bell = |z: f64| (-0.5 * z * z).exp();
    let whole = (2.0 * std::f64::consts::PI).sqrt() * 0.954_499_7;
    close(&v["value"], 50.0 * S * 60.0 * (whole - 4.0 * bell(2.0)), 0.01);
    // The whole peak is 376. Its ends sit on the steep flanks, where the level read off the trace moves a little.
    assert!(v["steadiness"]["low"].as_f64().unwrap() > 255.0 && v["steadiness"]["high"].as_f64().unwrap() < 285.0, "{}", v["steadiness"]);
    close(&way(&v, "Without the hand edits")["value"], 50.0 * S * 60.0 * (2.0 * std::f64::consts::PI).sqrt(), 0.003);
}

#[test]
fn nonsense_is_answered_with_words() {
    let mut e = Engine::default();
    let id = open(&mut e, "one.csv", &text(&[(4.0, 50.0, S)], 0.01, 5));
    let flat = open(&mut e, "flat.csv", &format!("Time (min),DAD (mAU)\n{}", (0..200).map(|i| format!("{},1\n", i as f64 / 100.0)).collect::<String>()));
    for (op, p) in [
        ("explain", json!({})), ("steady", json!({})), ("steady", json!({ "runs": 3 })), ("steady", json!({ "runs": [{ "id": 77 }] })),
        ("explain", json!({ "runs": [{ "id": id }], "run": id })), ("explain", json!({ "runs": [{ "id": id }], "run": id, "peak": 1e9 as u64 })),
        ("explain", json!({ "runs": [{ "id": id }], "run": id, "compound": "Nobody" })), ("explain", json!({ "runs": [], "run": id, "peak": 0 })),
        ("explain", json!({ "runs": [{ "id": id }], "run": 5000, "peak": 0 })), ("explain", json!({ "runs": [{ "id": id }], "run": "x", "peak": 0 })),
        ("explain", json!({ "runs": [{ "id": flat }], "run": flat, "peak": 0 })), ("steady", json!({ "runs": [{ "id": id }], "method": 5 })),
        ("steady", json!({ "runs": [{ "id": id }], "method": { "integration": [1] } })), ("steady", json!({ "runs": [{ "id": id }], "method": { "integration": { "peak_width_min": -1 } } })),
    ] {
        assert!(!e.call(op, p.clone(), &[]).unwrap_err().is_empty(), "{op} {p}");
    }
    assert_eq!(e.call("steady", json!({ "runs": [] }), &[]).unwrap()["runs"], json!([]));
    assert_eq!(e.call("steady", json!({ "runs": [{ "id": flat }] }), &[]).unwrap()["runs"][0]["peaks"], json!([]));
    let wide = e.call("steady", json!({ "runs": [{ "id": id }], "method": { "integration": { "peak_width_min": 1e300, "widening": 0.9 } } }), &[]);
    assert!(wide.is_ok());
}

#[test]
fn closed_runs_are_forgotten() {
    let (mut e, p, id) = sequence(&[5.0, 10.0, 25.0], &[5.0, 10.0, 25.0]);
    e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap();
    e.call("close", json!({ "id": id }), &[]).unwrap();
    assert!(e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).is_err());
}

// Together with the other parts -------------------------------------------

/// The amount that the whole sequence gives this run.
fn amount(e: &mut Engine, p: &Value, id: &Value) -> Value {
    let out = e.call("process", p.clone(), &[]).unwrap();
    out["runs"].as_array().unwrap().iter().find(|r| r["id"] == *id).unwrap()["amounts"][0]["amount"].clone()
}

/// Standards of 10 and 30 stand around every sample, and the detector loses a tenth from set to set.
/// All samples hold 20. Only the standards beside a sample give that.
#[test]
fn a_bracketed_result_is_explained_by_its_own_bracket() {
    let mut e = Engine::default();
    let mut runs = vec![];
    let mut samples = vec![];
    for (set, gain) in [1.0, 0.9, 0.8].into_iter().enumerate() {
        for a in [10.0, 30.0] {
            let id = open(&mut e, &format!("Std {a} set {set}.csv"), &text(&[(3.0, 10.0 * a * gain, S)], 0.01, 7 + set as u64));
            runs.push(json!({ "id": id, "role": "standard", "amount": a }));
        }
        if set < 2 {
            let id = open(&mut e, &format!("Sample {set}.csv"), &text(&[(3.0, 200.0 * (gain - 0.05), S)], 0.01, 70 + set as u64));
            samples.push(id.clone());
            runs.push(json!({ "id": id, "role": "unknown" }));
        }
    }
    let p = json!({ "method": { "compounds": [{ "name": "A", "retention_min": 3.0 }], "calibration": { "bracketing": "each", "curve": "linear_zero", "weight": "none" } }, "runs": runs });
    for (k, id) in samples.iter().enumerate() {
        let whole = amount(&mut e, &p, id);
        // The middle of two gains, so a line through both sets reads 20.
        close(&whole, 20.0, 2e-3);
        let v = e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap();
        assert_eq!(v["value"], whole, "sample {k}");
        assert_eq!(v["agrees"], true, "{}", v["steps"]);
        let used: Vec<bool> = v["standards"].as_array().unwrap().iter().map(|q| q["used"] == true).collect();
        assert_eq!(used, if k == 0 { [true, true, true, true, false, false] } else { [false, false, true, true, true, true] });
        let step = v["steps"].as_array().unwrap().iter().find(|s| s["title"] == "Calibration curve").unwrap()["text"].as_str().unwrap().to_string();
        assert!(step.contains("the 4 standards before and after this run"), "{step}");
        // One curve through all three sets lies at 0.9 of the first gain.
        close(&way(&v, "One curve through all standards")["value"], 20.0 * [0.95, 0.85][k] / 0.9, 3e-3);
        assert!(!v["moves"]["ways"].as_array().unwrap().iter().any(|w| w["what"].as_str().unwrap().contains(&format!("set {}", [2, 0][k]))), "a standard that does not count is offered");
        let word = e.call("steady", with(&p, json!({ "only": [id] })), &[]).unwrap();
        assert_eq!(word["runs"][0]["peaks"][0]["steady"], v["steadiness"]["steady"]);
    }
}

/// 250 mg in 100, 5 of it made up to 50, and an average tablet of 300 mg: 20 × 100 × 50/5 × 300/250.
#[test]
fn a_weighed_tablet_is_worked_back_in_the_open() {
    let (mut e, mut p, id) = sequence(&[5.0, 10.0, 25.0, 50.0], &[5.0, 10.0, 25.0, 50.0]);
    let last = p["runs"].as_array().unwrap().len() - 1;
    p["runs"][last] = json!({ "id": id, "role": "unknown", "prep": { "weight": 250, "volumes": [100, [5, 50]], "unit_weight": 300 } });
    let v = e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap();
    assert_eq!(v["agrees"], true, "{}", v["steps"]);
    let step = v["steps"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(step["title"], "Back to the sample");
    close(&step["value"], 24000.0, 2e-3);
    assert!((answer(&step) - step["value"].as_f64().unwrap()).abs() < 0.1, "{step}");
}

#[test]
fn one_level_is_explained_as_one_level() {
    let (mut e, mut p, id) = sequence(&[20.0, 20.0, 20.0], &[20.0, 20.0, 20.0]);
    p["method"]["calibration"]["curve"] = json!("one_point");
    let whole = amount(&mut e, &p, &id);
    close(&whole, 100.0, 2e-3);
    let v = e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap();
    assert_eq!((&v["value"], &v["agrees"]), (&whole, &json!(true)), "{}", v["steps"]);
    let words = v.to_string();
    assert!(words.contains("One level: the mean of response over amount, from 3 standards"), "{words}");
    assert!(!words.contains("eighting") && !words.contains("Weighted"), "weights mean nothing here: {words}");
}

/// Another run states its internal standard, so this one cannot be taken for 1. The run that says so
/// has to be heard although nobody asks about it.
#[test]
fn a_missing_internal_standard_stays_missing() {
    let (mut e, mut p, id) = sequence(&[5.0, 10.0, 25.0], &[5.0, 10.0, 25.0]);
    p["method"]["calibration"]["internal"] = json!("B");
    let other = open(&mut e, "Other.csv", &text(&[(3.0, 100.0, S), (6.0, 40.0, 1.4 * S)], 0.01, 5));
    p["runs"].as_array_mut().unwrap().push(json!({ "id": other, "role": "unknown", "amounts": { "B": 2 } }));
    assert_eq!(amount(&mut e, &p, &id), Value::Null);
    let v = e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap();
    assert_eq!(v["of"], "area");
    assert!(v["steps"].to_string().contains("It cannot be guessed"), "{}", v["steps"]);
}

/// A run in millilitres beside a method in minutes: measured by itself, and never called steady only
/// because the method cannot reach it.
#[test]
fn a_run_in_millilitres_is_judged_by_itself() {
    let (mut e, mut p, _) = sequence(&[5.0, 10.0, 25.0], &[5.0, 10.0, 25.0]);
    let t = text(&[(3.0, 50.0, S), (3.13, 30.0, S), (7.0, 80.0, S)], 0.05, 8).replace("Time (min)", "ml");
    let id = open(&mut e, "column.csv", &t);
    p["runs"].as_array_mut().unwrap().push(json!({ "id": id, "role": "unknown" }));
    let out = e.call("process", p.clone(), &[]).unwrap();
    let peaks = out["runs"].as_array().unwrap().last().unwrap()["peaks"].clone();
    let all = e.call("steady", p.clone(), &[]).unwrap();
    let ids: Vec<&Value> = all["runs"].as_array().unwrap().iter().map(|r| &r["id"]).collect();
    assert_eq!(ids, p["runs"].as_array().unwrap().iter().map(|r| &r["id"]).collect::<Vec<_>>(), "in the order of the sequence");
    let said = all["runs"].as_array().unwrap().last().unwrap()["peaks"].as_array().unwrap();
    assert_eq!(said.len(), peaks.as_array().unwrap().len());
    for (w, q) in said.iter().zip(peaks.as_array().unwrap()) {
        assert_eq!(w["value"], q["area"], "the same peak as on the screen");
    }
    assert!(said.iter().any(|w| w["spread_percent"].as_f64().is_none_or(|s| s > 0.0)), "other widths have to be tried: {said:?}");
    let v = e.call("explain", with(&p, json!({ "run": id, "peak": said.len() - 1 })), &[]).unwrap();
    assert_eq!((&v["measured_in"], &v["unit"], &v["agrees"]), (&json!("ml"), &json!("mAU·ml"), &json!(true)), "{}", v["steps"]);
    let words = v.to_string();
    assert!(!words.contains(" min") && !words.contains("× 60") && !words.contains("60 seconds"), "{words}");
    assert!(e.call("explain", with(&p, json!({ "run": id, "compound": "A" })), &[]).unwrap_err().contains("not measured along the same axis"));
}
