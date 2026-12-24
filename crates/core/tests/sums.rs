//! The sums on top of the peaks. Every number to hit comes from outside this program: worked by
//! hand, with NumPy, or printed in the source named beside it.
use isocratic_core::{assay::*, engine::Engine, related};
use serde_json::{json, Value};

/// Bells of (time, area), 0.05 min wide, on a flat line without noise, one point every 0.005 min.
fn text(peaks: &[(f64, f64)], extra: impl Fn(usize) -> f64) -> String {
    let mut t = String::from("Time (min),Signal (mAU)\n");
    for i in 0..=2000 {
        let x = i as f64 * 0.005;
        let y: f64 = peaks.iter().map(|(c, a)| a / (0.05 * (2.0 * std::f64::consts::PI).sqrt() * 60.0) * (-0.5 * ((x - c) / 0.05).powi(2)).exp()).sum();
        t += &format!("{x:.4},{:.9}\n", y + extra(i));
    }
    t
}

fn run(e: &mut Engine, name: &str, peaks: &[(f64, f64)]) -> Value {
    e.call("open", json!({ "name": format!("{name}.csv") }), text(peaks, |_| 0.0).as_bytes()).unwrap()["id"].clone()
}

/// A batch from (name, peaks, what the project says about the run).
fn batch(method: Value, runs: &[(&str, &[(f64, f64)], Value)]) -> (Engine, Value) {
    let mut e = Engine::default();
    // No two injections are the same to the last digit, so each lies a hair higher than the one before.
    let list: Vec<Value> = runs.iter().enumerate().map(|(k, (name, peaks, say))| {
        let mut r = say.clone();
        r["id"] = e.call("open", json!({ "name": format!("{name}.csv") }), text(peaks, |_| k as f64 * 1e-3).as_bytes()).unwrap()["id"].clone();
        r
    }).collect();
    (e, json!({ "method": method, "runs": list }))
}

fn go(method: Value, runs: &[(&str, &[(f64, f64)], Value)]) -> Value {
    let (mut e, p) = batch(method, runs);
    e.call("process", p, &[]).unwrap()
}

fn refused(method: Value, runs: &[(&str, &[(f64, f64)], Value)]) -> String {
    let (mut e, p) = batch(method, runs);
    e.call("process", p, &[]).unwrap_err()
}

#[track_caller]
fn near(v: &Value, want: f64, by: f64) {
    let got = v.as_f64().unwrap_or_else(|| panic!("{v} should be {want}"));
    assert!((got - want).abs() <= by, "{got} should be {want}");
}

fn drug() -> Value {
    json!([{ "name": "Drug", "retention_min": 4.0, "window_min": 0.2 }])
}
fn with_internal() -> Value {
    json!({ "compounds": [{ "name": "Drug", "retention_min": 4.0, "window_min": 0.2 }, { "name": "IS", "retention_min": 7.0, "window_min": 0.2 }], "calibration": { "internal": "IS" } })
}
/// Four levels at 30 area units for one of amount.
const LEVELS: [(&str, [(f64, f64); 1], f64); 4] = [("s5", [(4.0, 150.0)], 5.0), ("s10", [(4.0, 300.0)], 10.0), ("s20", [(4.0, 600.0)], 20.0), ("s40", [(4.0, 1200.0)], 40.0)];
fn levels() -> Vec<(&'static str, &'static [(f64, f64)], Value)> {
    LEVELS.iter().map(|(n, p, a)| (*n, &p[..], json!({ "role": "standard", "amount": a }))).collect()
}
fn failed(out: &Value) -> u64 {
    out["failed"].as_u64().unwrap()
}
fn says(v: &Value, words: &str) -> bool {
    v.to_string().contains(words)
}

// ---- The internal standard ----

#[test]
fn a_missing_amount_of_internal_standard_is_not_taken_as_one() {
    // 2 of internal standard in every standard, and in a sample that holds 20 of the drug.
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = vec![];
    let made: Vec<[(f64, f64); 2]> = LEVELS.iter().map(|l| [(4.0, l.1[0].1), (7.0, 500.0)]).collect();
    for (l, p) in LEVELS.iter().zip(&made) {
        runs.push((l.0, p, json!({ "role": "standard", "amounts": { "Drug": l.2, "IS": 2.0 } })));
    }
    runs.push(("said", &[(4.0, 600.0), (7.0, 500.0)], json!({ "amounts": { "IS": 2.0 } })));
    runs.push(("not said", &[(4.0, 600.0), (7.0, 500.0)], json!({})));
    runs.push(("zero", &[(4.0, 600.0), (7.0, 500.0)], json!({ "amounts": { "IS": 0.0 } })));
    let out = go(with_internal(), &runs);
    near(&out["runs"][4]["amounts"][0]["amount"], 20.0, 1e-4);
    assert_eq!(out["runs"][4]["verdict"]["state"], "usable", "{}", out["runs"][4]["verdict"]);
    for n in [5, 6] {
        assert_eq!(out["runs"][n]["amounts"][0]["amount"], Value::Null);
        assert_eq!(out["runs"][n]["amounts"][0]["note"], "internal standard amount missing");
        assert_eq!(out["runs"][n]["verdict"]["state"], "not usable");
    }
    assert_eq!((failed(&out), out["problems"].as_array().unwrap().len()), (2, 2));
}

#[test]
fn an_internal_standard_that_answers_weakly_marks_the_sample() {
    // USP and EMA leave the range to the method. Without one it is 50 to 150% of the standards.
    let made: Vec<[(f64, f64); 2]> = LEVELS.iter().map(|l| [(4.0, l.1[0].1), (7.0, 500.0)]).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = LEVELS.iter().zip(&made).map(|(l, p)| (l.0, &p[..], json!({ "role": "standard", "amount": l.2 }))).collect();
    runs.push(("weak", &[(4.0, 240.0), (7.0, 200.0)], json!({})));
    let out = go(with_internal(), &runs);
    near(&out["runs"][4]["amounts"][0]["amount"], 20.0, 1e-4);
    assert_eq!(out["runs"][4]["verdict"]["state"], "look");
    assert!(says(&out["runs"][4]["verdict"], "40%"), "{}", out["runs"][4]["verdict"]);
}

// ---- Repeats ----

#[test]
fn repeats_never_mix_amounts_and_areas() {
    // Quadratic, y = 40x - 0.38x²: 648 is 20, and 1100 lies above the top of the curve at 1052.6.
    let f = |x: f64| 40.0 * x - 0.38 * x * x;
    let made: Vec<(f64, [(f64, f64); 1])> = [5.0, 10.0, 20.0, 30.0, 40.0, 50.0].iter().map(|x| (*x, [(4.0, f(*x))])).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = made.iter().map(|(x, p)| ("s", &p[..], json!({ "role": "standard", "amount": x }))).collect();
    runs.push(("tea", &[(4.0, 648.0)], json!({ "sample": "tea" })));
    runs.push(("tea2", &[(4.0, 1100.0)], json!({ "sample": "tea" })));
    let mut method = json!({ "compounds": drug(), "calibration": { "curve": "quadratic" } });
    let r = go(method.clone(), &runs)["repeats"][0].clone();
    near(&r["mean"], 20.0, 1e-3);
    assert_eq!((r["count"].as_u64(), r["injections"].as_u64(), r["missing"].as_u64(), &r["rsd_percent"]), (Some(1), Some(2), Some(1), &Value::Null));
    // With a limit, what cannot be measured has not passed.
    method["limits"] = json!({ "max_rsd_percent": 50.0 });
    assert_eq!(go(method, &runs)["repeats"][0]["pass"], false);
}

#[test]
fn standards_repeat_by_their_response() {
    // Chemist's test 1A: RSD of 3000, 3006, 2991, 3003, 3000 is 0.18708% (NumPy, n - 1). A line with
    // a large intercept makes the amounts look twice as steady as the areas are.
    let made: Vec<(f64, [(f64, f64); 1])> = [(5.0, 80.0), (10.0, 130.0), (20.0, 230.0), (40.0, 430.0)].iter().map(|(x, y)| (*x, [(4.0, *y)])).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = made.iter().map(|(x, p)| ("s", &p[..], json!({ "role": "standard", "amount": x }))).collect();
    runs.push(("a", &[(4.0, 58.0)], json!({ "role": "check", "amount": 3.0 })));
    runs.push(("b", &[(4.0, 62.0)], json!({ "role": "check", "amount": 3.0 })));
    let r = go(json!({ "compounds": drug() }), &runs)["repeats"][0].clone();
    // 100 · 2√2 / 60 for the areas, 100 · 0.2√2 / 3 for the amounts 2.8 and 3.2.
    near(&r["rsd_percent"], 4.714045, 1e-4);
    near(&r["amount_rsd_percent"], 9.428090, 1e-2);
    assert_eq!(r["of"], "response");
}

#[test]
fn a_standard_left_out_stays_out_of_the_repeats_and_equal_amounts_meet() {
    let mut runs = levels();
    runs.push(("s10b", &[(4.0, 300.0)], json!({ "role": "standard", "amounts": { "Drug": 10.0 } })));
    runs.push(("s10c", &[(4.0, 900.0)], json!({ "role": "standard", "amount": 10.0, "skip": ["Drug"] })));
    let out = go(json!({ "compounds": drug() }), &runs);
    assert_eq!(out["repeats"][0]["count"], 2, "10 written in two ways is the same 10");
    near(&out["repeats"][0]["rsd_percent"], 0.0, 1e-6);
}

// ---- Nothing found, nothing passed ----

#[test]
fn nothing_found_is_a_failure() {
    let empty: &[(f64, f64)] = &[(8.0, 500.0)];
    let runs: Vec<(&str, &[(f64, f64)], Value)> = vec![("a", empty, json!({ "role": "standard", "amount": 1.0 })), ("b", empty, json!({ "role": "standard", "amount": 2.0 })), ("c", empty, json!({ "role": "check", "amount": 2.0 })), ("d", empty, json!({}))];
    let out = go(json!({ "compounds": drug() }), &runs);
    assert_eq!(out["curves"][0]["pass"], false);
    assert_eq!(out["curves"][0]["problem"], "Drug was not found in any standard");
    assert_eq!(failed(&out), 2, "the curve and the check: {}", out["runs"][2]["checks"]);
    assert_eq!(out["runs"][3]["verdict"]["state"], "not usable");
}

#[test]
fn a_check_nobody_can_judge_is_named() {
    let mut runs = levels();
    runs.push(("c", &[(4.0, 300.0)], json!({ "role": "check" })));
    let out = go(json!({ "compounds": drug() }), &runs);
    let named: Vec<&Value> = out["untested"].as_array().unwrap().iter().filter(|u| u["check"] == "Error %").collect();
    assert_eq!(named.len(), 1);
    assert_eq!(named[0]["why"], "no amount is stated for it");
    // Leaving a check out does not make it pass.
    let mut runs = levels();
    runs.push(("c", &[(4.0, 600.0)], json!({ "role": "check", "amount": 10.0, "skip": ["Drug"] })));
    let out = go(json!({ "compounds": drug() }), &runs);
    assert_eq!(failed(&out), 1);
    near(&out["runs"][4]["amounts"][0]["error_percent"], 100.0, 1e-4);
}

#[test]
fn slips_of_the_pen_are_refused_unless_the_project_was_saved_so() {
    for (say, word) in [(json!({ "role": "standard", "amounts": { "Drugg": 5.0 } }), "Drugg"), (json!({ "role": "standard", "amount": 5.0, "skip": ["drug"] }), "drug"), (json!({ "role": "standard", "amount": 5.0, "dilution": 2.0 }), "dilution"), (json!({ "prep": { "weigth": 1.0 } }), "weigth")] {
        let e = refused(json!({ "compounds": drug() }), &[("s", &[(4.0, 300.0)], say.clone())]);
        assert!(e.contains(word), "{e}");
    }
    let (mut e, mut p) = batch(json!({ "compounds": drug() }), &[("s", &[(4.0, 300.0)], json!({ "role": "standard", "amount": 5.0, "skip": ["gone"] }))]);
    p["saved"] = json!(true);
    let out = e.call("process", p, &[]).unwrap();
    assert!(says(&out["runs"][0]["notes"], "gone"), "it opens, with a note");
}

// ---- A word on every sample ----

#[test]
fn a_failed_check_marks_the_samples_beside_it() {
    let mut runs = levels();
    let good = || json!({ "role": "check", "amount": 10.0 });
    runs.push(("c1", &[(4.0, 300.0)], good()));
    runs.push(("first", &[(4.0, 450.0)], json!({})));
    runs.push(("c2", &[(4.0, 300.0)], good()));
    runs.push(("second", &[(4.0, 450.0)], json!({})));
    runs.push(("c3", &[(4.0, 600.0)], good()));
    runs.push(("third", &[(4.0, 450.0)], json!({})));
    let out = go(json!({ "compounds": drug() }), &runs);
    let state = |n: usize| out["runs"][n]["verdict"]["state"].as_str().unwrap();
    assert_eq!([state(5), state(7), state(9)], ["usable", "not usable", "not usable"]);
    assert!(says(&out["runs"][7]["verdict"], "Check c3: Drug, too far from the stated amount"), "{}", out["runs"][7]["verdict"]);
    let cause = &out["runs"][7]["causes"][0];
    assert_eq!((&cause["hard"], &cause["compounds"], &cause["check"], &cause["place"]), (&json!(true), &json!(["Drug"]), &json!("Error %"), &json!(9)), "{cause}");
    assert!(out["runs"][4].get("verdict").is_none(), "only samples get one");
}

#[test]
fn a_blank_that_holds_the_drug_marks_the_sample() {
    // 3 in the blank against 150 in the sample is 2%.
    let mut runs = levels();
    runs.push(("blank", &[(4.0, 3.0)], json!({ "role": "blank" })));
    runs.push(("tea", &[(4.0, 150.0)], json!({})));
    let out = go(json!({ "compounds": drug() }), &runs);
    assert_eq!(out["runs"][5]["verdict"], json!({ "state": "look", "reasons": ["A blank holds 2% as much Drug as this sample"] }));
    assert_eq!(out["runs"][5]["causes"], json!([{ "text": "A blank holds 2% as much Drug as this sample", "hard": false, "compounds": ["Drug"] }]));
    assert_eq!(out["not_tested"], 4, "a computed trace has no noise to test, and that is said");
}

#[test]
fn an_injection_that_holds_almost_nothing_is_named() {
    let full: &[(f64, f64)] = &[(3.0, 5000.0), (4.0, 450.0)];
    let mut runs = levels();
    for n in ["a", "b", "c"] {
        runs.push((n, full, json!({})));
    }
    runs.push(("d", &[(4.0, 20.0)], json!({})));
    let out = go(json!({ "compounds": drug() }), &runs);
    assert!(says(&out["runs"][7]["notes"], "The injection may have failed"), "{}", out["runs"][7]["notes"]);
    assert!(!says(&out["runs"][6]["notes"], "failed"));
}

// ---- What the file says ----

#[test]
fn a_dilution_in_the_file_is_not_passed_over() {
    let mut e = Engine::default();
    let mut runs: Vec<Value> = LEVELS.iter().map(|(n, p, a)| { let id = run(&mut e, n, p); json!({ "id": id, "role": "standard", "amount": a }) }).collect();
    let body = text(&[(4.0, 300.0)], |_| 0.0);
    let open = e.call("open", json!({ "name": "u.csv" }), format!("Sample Name\ttea\nDilution Factor\t10\nTime (min)\tSignal (mAU)\n{}", body.split_once('\n').unwrap().1.replace(',', "\t")).as_bytes()).unwrap();
    assert_eq!(open["hints"]["dilution"], 10.0, "the reader sees it");
    runs.push(json!({ "id": open["id"] }));
    let mut p = json!({ "method": { "compounds": drug() }, "runs": runs });
    let out = e.call("process", p.clone(), &[]).unwrap();
    assert!(says(&out["runs"][4]["notes"], "diluted 10 times"), "{}", out["runs"][4]["notes"]);
    p["runs"][4]["dilution"] = json!(10.0);
    let out = e.call("process", p, &[]).unwrap();
    near(&out["runs"][4]["amounts"][0]["amount"], 100.0, 1e-3);
    assert_eq!(out["runs"][4]["notes"], json!([]));
}

// ---- Curves ----

#[test]
fn a_curve_that_bends_back_says_so_on_every_sample() {
    // y = 40x - 0.5x² has its top at 40, below the highest standard of 50.
    let made: Vec<(f64, [(f64, f64); 1])> = [5.0, 10.0, 20.0, 30.0, 50.0].iter().map(|x| (*x, [(4.0, 40.0 * x - 0.5 * x * x)])).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = made.iter().map(|(x, p)| ("s", &p[..], json!({ "role": "standard", "amount": x }))).collect();
    runs.push(("tea", &[(4.0, 750.0)], json!({})));
    let out = go(json!({ "compounds": drug(), "calibration": { "curve": "quadratic" } }), &runs);
    near(&out["runs"][5]["amounts"][0]["amount"], 30.0, 1e-3);
    assert!(says(&out["runs"][5]["amounts"][0]["flags"], "turns down again"));
    assert_eq!(out["curves"][0]["fit"]["lod"], Value::Null, "the usual formula is for a straight line");
}

// ---- One point, with its preparation ----

#[test]
fn an_assay_against_one_standard() {
    // S/chemist, test 1A. 25.12 mg of 99.5% in 50 mL, 5 to 50 mL. 612.4 mg of powder from tablets of
    // 305.8 mg in 250 mL, 5 to 50 mL. The label says 62.5 mg. Worked with NumPy: 98.1163 and 98.2494.
    let std = |a: f64| [(4.0, a)];
    let areas: Vec<[(f64, f64); 1]> = [3000.0, 3006.0, 2991.0, 3003.0, 3000.0].into_iter().map(std).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = areas.iter().map(|p| ("std", &p[..], json!({ "role": "standard", "prep": { "weight": 25.12, "purity_percent": 99.5, "volumes": [50, [5, 50]] } }))).collect();
    let tablet = json!({ "sample": "tablets", "prep": { "weight": 612.4, "volumes": [250, [5, 50]], "unit_weight": 305.8, "label_claim": 62.5 } });
    runs.push(("t1", &[(4.0, 2948.0)], tablet.clone()));
    runs.push(("t2", &[(4.0, 2952.0)], tablet));
    let out = go(json!({ "compounds": drug(), "calibration": { "curve": "one_point", "unit": "mg/mL" }, "limits": { "max_rsd_percent": 2.0 } }), &runs);
    near(&out["runs"][0]["prepared"]["amount"], 0.0499888, 1e-12);
    near(&out["repeats"][0]["rsd_percent"], 0.18708, 1e-4);
    near(&out["runs"][5]["amounts"][0]["prepared"]["percent_of_label"], 98.1163, 1e-3);
    near(&out["runs"][6]["amounts"][0]["prepared"]["percent_of_label"], 98.2494, 1e-3);
    // 100 · 61.3227/62.5: what one tablet holds, in mg.
    near(&out["runs"][5]["amounts"][0]["prepared"]["content"], 61.3227, 1e-3);
    assert_eq!(out["curves"][0]["fit"]["r2"], Value::Null, "one level lies on every line");
    assert_eq!(failed(&out), 0, "{out}");
    assert!(says(&out["runs"][5]["amounts"][0]["prepared"]["sum"], "× 250 × 50/5 × 305.8/612.4"), "{}", out["runs"][5]["amounts"][0]["prepared"]["sum"]);
}

#[test]
fn one_point_does_not_reach_far() {
    let runs: Vec<(&str, &[(f64, f64)], Value)> = vec![("s", &[(4.0, 300.0)], json!({ "role": "standard", "amount": 10.0 })), ("near", &[(4.0, 330.0)], json!({})), ("far", &[(4.0, 450.0)], json!({}))];
    let out = go(json!({ "compounds": drug(), "calibration": { "curve": "one_point" } }), &runs);
    near(&out["runs"][1]["amounts"][0]["amount"], 11.0, 1e-5);
    assert_eq!(out["runs"][1]["amounts"][0]["note"], Value::Null);
    assert_eq!(out["runs"][2]["amounts"][0]["note"], "outside 80 to 120% of the standard");
    // Without choosing it, one level is still refused, with the way out.
    let out = go(json!({ "compounds": drug() }), &runs[..1]);
    assert!(says(&out["curves"][0]["problem"], "choose one point"));
}

#[test]
fn a_preparation_that_cannot_be_is_refused() {
    for (p, word) in [(json!({ "weight": 0 }), "weight"), (json!({ "purity_percent": -1 }), "purity"), (json!({ "volumes": [0] }), "volume"), (json!({ "volumes": [50, [50, 5]] }), "made up to"), (json!({ "volumes": [50, 5] }), "first volume"), (json!({ "volumes": [[0, 5]] }), "volume"), (json!({ "label_claims": { "Drug": 0 } }), "label")] {
        let e = refused(json!({ "compounds": drug() }), &[("s", &[(4.0, 300.0)], json!({ "prep": p }))]);
        assert!(e.contains(word), "{e}");
    }
    let e = refused(json!({ "compounds": drug() }), &[("s", &[(4.0, 300.0)], json!({ "dilution": 10.0, "prep": { "volumes": [50, [5, 50]] } }))]);
    assert!(e.contains("counts twice"), "{e}");
}

// ---- Bracketing ----

/// Standards at 1.00, 0.98, 0.96 and 0.94 of their response with a sample of 100% between each two.
fn drifting(mode: &str, limits: Value) -> Value {
    let p: Vec<[(f64, f64); 1]> = [1.0, 0.99, 0.98, 0.97, 0.96, 0.95, 0.94].iter().map(|g| [(4.0, 3000.0 * g)]).collect();
    let runs: Vec<(&str, &[(f64, f64)], Value)> = p.iter().enumerate().map(|(i, p)| (["std", "u1", "std", "u2", "std", "u3", "std"][i], &p[..], if i % 2 == 0 { json!({ "role": "standard", "amount": 100.0 }) } else { json!({}) })).collect();
    go(json!({ "compounds": drug(), "calibration": { "curve": "one_point", "bracketing": mode }, "limits": limits }), &runs)
}

#[test]
fn standards_on_both_sides_take_out_drift() {
    // S/chemist, test 2, worked with NumPy.
    let each = drifting("each", json!({}));
    let whole = drifting("overall", json!({}));
    for (n, want) in [(1, 102.06), (3, 100.0), (5, 97.94)] {
        near(&each["runs"][n]["amounts"][0]["amount"], 100.0, 0.005);
        near(&whole["runs"][n]["amounts"][0]["amount"], want, 0.005);
        assert_eq!(each["runs"][n]["verdict"]["state"], "usable", "{}", each["runs"][n]["verdict"]);
        assert_eq!(whole["runs"][n]["verdict"]["state"], "look");
    }
    near(&each["drift"][0]["percent"], -6.0, 1e-3);
    assert_eq!(each["drift"][0]["sets"], 4);
    assert_eq!(each["runs"][1]["amounts"][0]["bracket"], json!({ "before": [1], "after": [3] }));
    // A limit on drift decides whatever the mode.
    let out = drifting("each", json!({ "max_drift_percent": 5.0 }));
    assert_eq!((&out["drift"][0]["pass"], &out["runs"][1]["verdict"]["state"]), (&json!(false), &json!("not usable")));
}

#[test]
fn drift_shows_when_nothing_takes_it_out() {
    let out = drifting("none", json!({}));
    near(&out["drift"][0]["percent"], -6.0, 1e-3);
    assert!(says(&out["curves"][0]["notes"], "-6.0%") && says(&out["runs"][3]["verdict"], "drift"));
}

#[test]
fn a_sample_after_the_last_standard_has_no_bracket() {
    let runs: Vec<(&str, &[(f64, f64)], Value)> = vec![("s", &[(4.0, 300.0)], json!({ "role": "standard", "amount": 10.0 })), ("a", &[(4.0, 300.0)], json!({})), ("s", &[(4.0, 300.0)], json!({ "role": "standard", "amount": 10.0 })), ("b", &[(4.0, 300.0)], json!({}))];
    let out = go(json!({ "compounds": drug(), "calibration": { "curve": "one_point", "bracketing": "each" } }), &runs);
    assert_eq!(out["runs"][1]["verdict"]["state"], "usable");
    assert_eq!(out["runs"][3]["verdict"]["state"], "not usable");
    assert!(says(&out["runs"][3]["verdict"], "There is no standard after it"));
    near(&out["runs"][3]["amounts"][0]["amount"], 10.0, 1e-4);
}

#[test]
fn sets_of_standards() {
    let s = sets_of(&["blank", "standard", "blank", "standard", "unknown", "standard", "check", "unknown"]);
    assert_eq!(s, vec![vec![1, 3], vec![5]]);
    assert_eq!((between(&s, 0), between(&s, 4), between(&s, 7)), ((None, Some(0)), (Some(0), Some(1)), (Some(1), None)));
    assert_eq!((between(&s, 3), between(&s, 5), between(&[], 2)), ((Some(0), Some(1)), (Some(0), Some(1)), (None, None)));
}

// ---- Related substances ----

/// S/chemist, test 3: a 0.1% solution with an area of 100, and impurities by area and response.
fn impurities(related: Value, more: &[(&str, &[(f64, f64)], Value)]) -> Value {
    let c = |name: &str, t: f64, r: f64| json!({ "name": name, "retention_min": t, "window_min": 0.1, "relative_response": r });
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = vec![
        ("ref", &[(4.0, 100.0)], json!({ "sample": "0.1% solution" })),
        ("batch 1", &[(2.0, 60.0), (3.0, 45.0), (4.0, 100000.0), (4.8, 120.0), (5.24, 54.0), (8.0, 30.0)], json!({})),
    ];
    runs.extend(more.iter().cloned());
    go(json!({ "compounds": [c("Drug", 4.0, 1.0), c("A", 2.0, 0.5), c("B", 3.0, 1.0), c("C", 4.8, 1.6), c("D", 8.0, 0.5)], "related": related }), &runs)
}
fn against_reference() -> Value {
    json!({ "main": "Drug", "against": "reference", "reference": { "sample": "0.1% solution", "percent": 0.1 }, "threshold_percent": 0.05 })
}

#[test]
fn related_substances_against_a_diluted_solution() {
    let out = impurities(against_reference(), &[]);
    let t = &out["runs"][1]["related"];
    let rows = t["peaks"].as_array().unwrap();
    // The trace holds 44.9996 for B, so it rounds down. Exactly 0.045 rounds to 0.05, and is not above 0.05.
    let want = [(0, 0.12, 0.12, true), (1, 0.045, 0.04, false), (3, 0.075, 0.08, true), (4, 0.054, 0.05, true), (5, 0.06, 0.06, true)];
    for (k, percent, rounded, reported) in want {
        near(&rows[k]["percent"], percent, 2e-4);
        assert_eq!((rows[k]["rounded"].as_f64(), rows[k]["reported"].as_bool()), (Some(rounded), Some(reported)), "{}", rows[k]);
    }
    near(&rows[4]["relative_retention"], 1.31, 1e-3);
    // 0.309 as a whole. Adding the rounded ones would give 0.31 here too; the sum itself is unrounded.
    near(&t["total"], 0.309, 5e-4);
    assert_eq!(t["total_rounded"], 0.31);
    assert!(out["runs"][0].get("related").is_none(), "the diluted solution is no sample");
}

#[test]
fn impurities_have_limits_of_their_own() {
    let mut q = against_reference();
    (q["limit_percent"], q["limit_total_percent"]) = (json!(0.1), json!(0.3));
    let out = impurities(q, &[]);
    let checks = out["runs"][1]["checks"].as_array().unwrap();
    let bad: Vec<&str> = checks.iter().filter(|c| c["pass"] == false).map(|c| c["compound"].as_str().unwrap()).collect();
    assert_eq!(bad, ["A", "All impurities"], "0.12 over 0.1, and 0.31 over 0.3");
    assert_eq!(checks.len(), 5);
}

#[test]
fn a_blank_takes_its_own_peaks_out() {
    let blank: &[(f64, f64)] = &[(2.0, 58.0), (4.8, 12.0)];
    let out = impurities(against_reference(), &[("blank", blank, json!({ "role": "blank" }))]);
    let t = &out["runs"][1]["related"];
    assert_eq!(t["peaks"][0]["ignored"], "also in the blank blank");
    near(&t["total"], 0.189, 5e-4);
    assert!(says(&t["notes"], "holds 10%"), "{}", t["notes"]);
}

#[test]
fn percentages_of_the_whole_and_of_the_main_peak() {
    // Raw areas 60/0.5 + 45 + 120/1.6 + 54 + 30/0.5 = 354 beside 100,000.
    let of = |against: &str| impurities(json!({ "main": "Drug", "against": against, "threshold_percent": 0.05, "ignore_before_min": 2.5 }), &[])["runs"][1]["related"].clone();
    let main = of("main");
    near(&main["peaks"][3]["percent"], 0.075, 1e-4);
    assert_eq!(main["peaks"][0]["ignored"], "before 2.5 min");
    near(&of("total")["peaks"][3]["percent"], 100.0 * 75.0 / 100234.0, 1e-4);
}

#[test]
fn rounding_goes_the_way_it_does_on_paper() {
    for (v, places, want) in [(0.075, 2, 0.08), (0.045, 2, 0.05), (0.0449999, 2, 0.04), (0.054, 2, 0.05), (1.005, 2, 1.01), (2.35, 1, 2.4), (-0.075, 2, -0.08), (0.0, 2, 0.0)] {
        assert_eq!(related::round(v, places), want, "{v}");
    }
}

#[test]
fn related_substances_without_their_solution_say_so() {
    let mut q = against_reference();
    q["reference"]["sample"] = json!("not here");
    let out = impurities(q, &[]);
    assert_eq!(out["runs"][1]["related"]["total"], Value::Null);
    assert!(says(&out["problems"], "no reference solution") && failed(&out) > 0);
}

// ---- Content uniformity ----

#[test]
fn acceptance_values_from_the_usp_questions() {
    // USP <905> frequently asked questions, the sets worked again with NumPy by the chemist.
    let d1 = [93.23, 96.79, 94.84, 93.98, 104.42, 111.78, 100.33, 102.06, 104.58, 101.98];
    let d2 = [101.58, 91.28, 103.95, 104.70, 93.25, 103.68, 86.04, 101.97, 105.06, 99.44];
    let e2 = [96.95, 103.50, 92.73, 95.76, 96.32, 102.28, 101.98, 103.42, 99.11, 89.25, 90.27, 92.17, 106.26, 99.47, 100.77, 104.39, 97.72, 96.04, 99.05, 95.54];
    let d3 = [103.40, 101.67, 101.60, 102.08, 96.10, 101.78, 96.74, 99.17, 105.00, 82.26];
    let e3 = [102.28, 73.80, 90.11, 93.47, 99.41, 97.10, 101.20, 96.20, 98.10, 100.74, 99.35, 94.78, 109.12, 98.94, 95.66, 100.30, 113.63, 95.21, 94.06, 106.05];
    let sets: [(Vec<f64>, f64, u64, &str); 5] = [(d1.to_vec(), 13.97, 0, "pass"), (d2.to_vec(), 15.84, 0, "test 20 more"), ([d2.to_vec(), e2.to_vec()].concat(), 10.73, 0, "pass"), (d3.to_vec(), 15.60, 0, "test 20 more"), ([d3.to_vec(), e3.to_vec()].concat(), 14.94, 1, "fail")];
    for (v, want, outside, verdict) in sets {
        let a = acceptance(&v, 100.0);
        near(&a["acceptance_value"], want, 0.005);
        assert_eq!((a["outside"].as_u64(), a["verdict"].as_str()), (Some(outside), Some(verdict)));
    }
    assert!(says(&acceptance(&[100.0; 9], 100.0), "10 units"));
    assert!(says(&acceptance(&[], 100.0), "10 units"));
}

#[test]
fn ten_tablets_through_the_whole_program() {
    let d1 = [93.23, 96.79, 94.84, 93.98, 104.42, 111.78, 100.33, 102.06, 104.58, 101.98];
    // Each in 100 mL with a label of 50 mg, so 100% is 0.5 mg/mL and gives 1500.
    let p: Vec<[(f64, f64); 1]> = d1.iter().map(|v| [(4.0, 15.0 * v)]).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = vec![("std", &[(4.0, 1500.0)], json!({ "role": "standard", "amount": 0.5 }))];
    runs.extend(p.iter().map(|p| ("tablet", &p[..], json!({ "prep": { "volumes": [100], "label_claim": 50 } }))));
    let out = go(json!({ "compounds": drug(), "calibration": { "curve": "one_point" }, "uniformity": { "compound": "Drug" } }), &runs);
    near(&out["uniformity"]["acceptance_value"], 13.97, 0.005);
    assert_eq!(out["uniformity"]["pass"], true);
}

#[test]
fn a_tablet_without_a_result_is_not_left_out_of_the_test() {
    let method = json!({ "compounds": drug(), "calibration": { "curve": "one_point" }, "uniformity": { "compound": "Drug" } });
    let good = [(4.0, 1500.0)];
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = vec![("std", &good, json!({ "role": "standard", "amount": 0.5 }))];
    let unit = json!({ "prep": { "volumes": [100], "label_claim": 50 } });
    runs.extend((0..10).map(|_| ("tablet", &good[..], unit.clone())));
    assert_eq!(go(method.clone(), &runs)["uniformity"]["pass"], true);
    // Twenty more in which nothing was found. Ten good ones must not speak for thirty.
    runs.extend((0..20).map(|_| ("empty", &[(8.0, 900.0)][..], unit.clone())));
    let out = go(method, &runs);
    assert_eq!(out["uniformity"]["pass"], false);
    assert_eq!(out["uniformity"]["without"].as_array().unwrap().len(), 20);
    assert!(says(&out["uniformity"]["problem"], "20 of 30 units") && failed(&out) > 0, "{}", out["uniformity"]);
}

#[test]
fn one_injection_under_two_names_is_one_measurement() {
    let mut e = Engine::default();
    let mut add = |name: &str, area: f64, say: Value| { let mut r = say; r["id"] = e.call("open", json!({ "name": format!("{name}.csv") }), text(&[(4.0, area)], |_| 0.0).as_bytes()).unwrap()["id"].clone(); r };
    let unit = json!({ "sample": "Tablet", "prep": { "volumes": [100], "label_claim": 50 } });
    let mut runs = vec![add("std", 1501.0, json!({ "role": "standard", "amount": 0.5 }))];
    runs.extend((0..10).map(|k| add(&format!("tablet{k}"), 1500.0, unit.clone())));
    let out = e.call("process", json!({ "method": { "compounds": drug(), "calibration": { "curve": "one_point" }, "uniformity": { "compound": "Drug" }, "limits": { "max_rsd_percent": 2 } }, "runs": runs }), &[]).unwrap();
    assert!(says(&out["uniformity"]["problem"], "9 of 10 units") && out["uniformity"]["pass"] == false, "{}", out["uniformity"]);
    assert!(out["repeats"][0]["pass"] == false && says(&out["repeats"][0]["notes"], "copy"), "{}", out["repeats"]);
    assert_eq!(out["runs"][1]["verdict"]["state"], "look");
    assert_eq!(out["runs"][1]["verdict"]["reasons"].as_array().unwrap().len(), 1, "said once, not nine times");
}

#[test]
fn a_dip_is_not_the_compound_when_the_standards_give_a_peak() {
    let mut runs = levels();
    runs.push(("dip", &[(4.0, -600.0), (7.0, 500.0)], json!({})));
    runs.push(("peak", &[(4.0, 600.0)], json!({})));
    let out = go(json!({ "compounds": drug(), "integration": { "dips": true } }), &runs);
    let (dip, peak) = (&out["runs"][4], &out["runs"][5]);
    assert!(dip["amounts"][0]["amount"].is_null() && says(&dip["amounts"][0]["note"], "other way"), "{}", dip["amounts"]);
    assert_eq!(dip["verdict"]["state"], "not usable");
    near(&peak["amounts"][0]["amount"], 20.0, 0.01);
    // Where the standards are dips too, a dip is what one looks for.
    let down: Vec<[(f64, f64); 1]> = [5.0, 10.0, 20.0, 40.0].iter().map(|a| [(4.0, -30.0 * a)]).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = down.iter().zip([5.0, 10.0, 20.0, 40.0]).map(|(p, a)| ("std", &p[..], json!({ "role": "standard", "amount": a }))).collect();
    runs.push(("dip", &[(4.0, -600.0)], json!({})));
    let out = go(json!({ "compounds": drug(), "integration": { "dips": true } }), &runs);
    near(&out["runs"][4]["amounts"][0]["amount"], 20.0, 0.01);
}

#[test]
fn the_internal_standard_is_no_impurity() {
    let mut method = with_internal();
    method["related"] = json!({ "main": "Drug", "against": "main", "limit_percent": 0.5, "limit_total_percent": 1 });
    let out = go(method, &[("std", &[(4.0, 3000.0), (7.0, 300.0)], json!({ "role": "standard", "amount": 100 })), ("pure", &[(4.0, 3000.0), (7.0, 300.0)], json!({})), ("dirty", &[(4.0, 3000.0), (5.5, 60.0), (7.0, 300.0)], json!({}))]);
    assert!(out["runs"][1]["related"]["pass"] == true && out["runs"][1]["related"]["peaks"][1]["ignored"] == "internal standard", "{}", out["runs"][1]["related"]);
    near(&out["runs"][1]["related"]["total"], 0.0, 1e-9);
    assert_eq!(out["runs"][2]["related"]["pass"], false);
    near(&out["runs"][2]["related"]["total"], 2.0, 0.01);
}

#[test]
fn checks_that_scatter_and_peaks_that_are_cut_off_mark_the_sample() {
    let mut runs = levels();
    runs.extend([("check", &[(4.0, 555.0)][..], json!({ "role": "check", "amount": 20 })), ("check", &[(4.0, 645.0)][..], json!({ "role": "check", "amount": 20 })), ("sample", &[(4.0, 600.0)][..], json!({}))]);
    let out = go(json!({ "compounds": drug(), "limits": { "max_rsd_percent": 2 } }), &runs);
    assert!(out["runs"][6]["verdict"]["state"] == "look" && says(&out["runs"][6]["verdict"]["reasons"], "Checks: repeats of Drug spread"), "{}", out["runs"][6]["verdict"]);
    // The detector stops at a height, and the amount is too low by nobody knows how much.
    let (mut e, mut p) = batch(json!({ "compounds": drug() }), &levels());
    let flat = text(&[(4.0, 900.0)], |_| 0.0).lines().map(|l| l.split_once(',').and_then(|(t, y)| Some(format!("{t},{}", y.parse::<f64>().ok()?.min(90.0)))).unwrap_or(l.into())).collect::<Vec<_>>().join("\n");
    let id = e.call("open", json!({ "name": "flat.csv" }), flat.as_bytes()).unwrap()["id"].clone();
    p["runs"].as_array_mut().unwrap().push(json!({ "id": id }));
    let out = e.call("process", p, &[]).unwrap();
    assert!(says(&out["runs"][4]["verdict"]["reasons"], "cut off at the limit of the detector"), "{}", out["runs"][4]["verdict"]);
}

// ---- Peaks: noise, hand edits, what lies below zero ----

#[test]
fn a_fast_detector_that_writes_whole_numbers_has_noise() {
    // Steps of one, most of them repeats, as a GC-FID writes at 50 points a second.
    let mut r = 7u64;
    let mut slow = 0.0;
    let y: Vec<f64> = (0..30000).map(|_| {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        slow = 0.9 * slow + 0.1 * ((r >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 3.0;
        (659.4 + slow).round()
    }).collect();
    let same = y.windows(2).filter(|w| w[0] == w[1]).count();
    assert!(same * 2 > y.len(), "most points repeat");
    assert!(isocratic_core::integrate::noise(&y) > 0.05);
    assert_eq!(isocratic_core::integrate::noise(&[5.0; 3000]), 0.0, "a flat line has none");
}

fn edited(edits: Value) -> Value {
    go(json!({}), &[("a", &[(4.0, 3000.0), (6.0, 1000.0)], json!({ "edits": edits }))])["runs"][0].clone()
}

#[test]
fn a_hand_baseline_through_a_peak_says_what_it_cost() {
    // From one standard deviation before the top: that end stands at exp(-1/2) = 61% of the height.
    let r = edited(json!([{ "kind": "set", "start_min": 3.95, "end_min": 4.3 }]));
    let p = r["peaks"].as_array().unwrap().iter().find(|p| p["manual"] == true).unwrap();
    assert!(says(&p["warnings"], "cuts through a peak: at 3.950 min it stands at 6"), "{}", p["warnings"]);
    assert!(p["area"].as_f64().unwrap() < 3000.0 * 0.6);
    near(&r["edits"][0]["area_before"], 3000.0, 1.0);
    // Drawn from foot to foot there is nothing to say.
    let r = edited(json!([{ "kind": "set", "start_min": 3.75, "end_min": 4.25 }]));
    let p = r["peaks"].as_array().unwrap().iter().find(|p| p["manual"] == true).unwrap();
    assert!(!says(&p["warnings"], "cuts through"), "{}", p["warnings"]);
}

#[test]
fn an_edit_that_does_nothing_says_so() {
    for (e, word) in [(json!({ "kind": "remove", "start_min": 1.0, "end_min": 2.0 }), "no peak"), (json!({ "kind": "split", "at_min": 1.0 }), "no peak"), (json!({ "kind": "set", "start_min": 40.0, "end_min": 50.0 }), "too few points")] {
        let r = edited(json!([e]));
        assert_eq!(r["edits"][0]["changed"], false);
        assert!(says(&r["notes"], "Hand edit 1 did nothing") && says(&r["notes"], word), "{}", r["notes"]);
    }
    assert!(refused(json!({}), &[("a", &[(4.0, 3000.0)], json!({ "edits": [{ "kind": "split", "at_min": 4.0, "at": 5 }] }))]).contains("at"));
}

#[test]
fn a_peak_below_zero_is_left_out_of_totals_out_loud() {
    let r = go(json!({}), &[("a", &[(4.0, 3000.0), (6.0, 1000.0)], json!({ "edits": [{ "kind": "set", "start_min": 4.05, "end_min": 5.0 }, { "kind": "set", "start_min": 4.3, "end_min": 5.95 }] }))])["runs"][0].clone();
    let below: Vec<&Value> = r["peaks"].as_array().unwrap().iter().filter(|p| p["area"].as_f64().unwrap() < 0.0).collect();
    assert!(!below.is_empty());
    assert!(says(&r["notes"], "negative area"), "{}", r["notes"]);
    let total: f64 = r["peaks"].as_array().unwrap().iter().filter(|p| p["area"].as_f64().unwrap() > 0.0).filter_map(|p| p["area_percent"].as_f64()).sum();
    assert!((total - 100.0).abs() < 1e-6, "{total}");
}

// ---- Hostile input ----

#[test]
fn nothing_here_brings_the_engine_down() {
    let runs = [("s", &[(4.0, 300.0)][..], json!({ "role": "standard", "amount": 1e308 })), ("t", &[(4.0, 1.0)][..], json!({ "role": "standard", "amount": 1e-308 })), ("u", &[][..], json!({}))];
    for curve in ["linear", "linear_zero", "quadratic", "one_point"] {
        for mode in ["none", "overall", "each"] {
            for weight in ["none", "1/x", "1/x2"] {
                go(json!({ "compounds": drug(), "calibration": { "curve": curve, "bracketing": mode, "weight": weight }, "uniformity": { "compound": "Drug" }, "related": { "main": "Drug" } }), &runs);
            }
        }
    }
    let out = go(json!({ "compounds": [], "calibration": { "bracketing": "each" } }), &[]);
    assert_eq!(out["runs"], json!([]));
    for bad in [json!({ "related": { "main": "None" } }), json!({ "uniformity": { "compound": "None" } }), json!({ "compounds": drug(), "related": { "main": "Drug", "threshold_percent": -1 } }), json!({ "compounds": drug(), "related": { "main": "Drug", "reference": { "sample": "x", "percent": 0 } } }), json!({ "limits": { "internal_range_percent": [150, 50] } }), json!({ "calibration": { "bracketing": "some" } })] {
        refused(bad, &[]);
    }
}

#[test]
fn a_method_from_before_still_works_unchanged() {
    // Exactly what the first version wrote.
    let old = json!({ "integration": {}, "compounds": [{ "name": "Drug", "retention_min": 4.0, "window_min": 0.15 }], "fixed_windows": false, "calibration": { "curve": "linear", "weight": "1/x", "height": false, "unit": "mg/L", "internal": null }, "void_min": null, "limits": { "min_resolution": 1.5, "min_tailing": 0.8, "max_tailing": 1.8, "min_plates": 2000.0, "min_signal_to_noise": 10.0, "min_r2": 0.995, "max_error_percent": 15.0, "max_rsd_percent": null } });
    let mut runs = levels();
    runs.push(("tea", &[(4.0, 450.0)], json!({ "dilution": 2.0 })));
    let out = go(old, &runs);
    near(&out["runs"][4]["amounts"][0]["amount"], 30.0, 1e-4);
    for field in ["engine", "runs", "curves", "repeats", "problems", "passed", "failed", "peak_width_min", "widening"] {
        assert!(out.get(field).is_some(), "{field}");
    }
}

#[test]
fn a_fault_of_one_compound_leaves_the_others_standing() {
    // Drug and Other both answer with 30 area units for one of amount.
    let both = |internal: bool| json!({ "compounds": [{ "name": "Drug", "retention_min": 4.0, "window_min": 0.2 }, { "name": "Other", "retention_min": 7.0, "window_min": 0.2 }], "calibration": if internal { json!({ "internal": "Other" }) } else { json!({}) } });
    let made: Vec<[(f64, f64); 2]> = LEVELS.iter().map(|l| [(4.0, l.1[0].1), (7.0, l.1[0].1)]).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = LEVELS.iter().zip(&made).map(|(l, p)| (l.0, &p[..], json!({ "role": "standard", "amounts": { "Drug": l.2, "Other": l.2 } }))).collect();
    // The check holds 10 of each, but Drug answers with twice that.
    runs.push(("Check 10", &[(4.0, 600.0), (7.0, 300.0)], json!({ "role": "check", "amounts": { "Drug": 10.0, "Other": 10.0 } })));
    runs.push(("sample", &[(4.0, 450.0), (7.0, 450.0)], json!({})));
    let out = go(both(false), &runs);
    assert_eq!(out["runs"][5]["verdict"], json!({ "state": "partly usable", "not_usable": ["Drug"], "others": "usable", "reasons": ["Check 10: Drug, too far from the stated amount"] }));

    // When both are off, nothing of the sample is left.
    runs[4].1 = &[(4.0, 600.0), (7.0, 600.0)];
    let out = go(both(false), &runs);
    assert_eq!(out["runs"][5]["verdict"]["state"], "not usable");
    assert!(out["runs"][5]["verdict"].get("not_usable").is_none());

    // The internal standard carries every amount, so losing it loses them all.
    runs[4].1 = &[(4.0, 300.0)];
    let kept = go(both(true), &runs);
    assert_eq!(kept["runs"][5]["verdict"]["state"], "not usable", "{}", kept["runs"][5]["verdict"]);
}

/// Areas in AU are a thousandth of those in mAU. Set against each other they once gave an amount a
/// thousand times too low, with every check passed.
#[test]
fn runs_in_two_units_are_never_set_against_each_other() {
    let mut e = Engine::default();
    let mut list: Vec<Value> = LEVELS.iter().map(|(n, p, a)| json!({ "id": run(&mut e, n, p), "role": "standard", "amount": a })).collect();
    let other = text(&[(4.0, 0.45)], |_| 0.0).replace("(mAU)", "(AU)");
    for role in ["unknown", "blank"] {
        list.push(json!({ "id": e.call("open", json!({ "name": format!("{role}.csv") }), other.as_bytes()).unwrap()["id"], "role": role }));
    }
    list.push(json!({ "id": run(&mut e, "tea", &[(4.0, 450.0)]) }));
    let out = e.call("process", json!({ "method": { "compounds": drug(), "limits": { "max_blank_percent": 5.0 } }, "runs": list }), &[]).unwrap();
    assert_eq!(out["runs"][4]["amounts"][0]["amount"], Value::Null);
    assert_eq!(out["runs"][4]["verdict"]["state"], "not usable");
    assert!(says(&out["runs"][4]["verdict"]["reasons"], "measured in AU, while the first standard was measured in mAU"), "{}", out["runs"][4]["verdict"]);
    // The other sample is right, but its blank says nothing about it.
    near(&out["runs"][6]["amounts"][0]["amount"], 15.0, 1e-4);
    assert_eq!(out["runs"][6]["verdict"]["state"], "look", "{}", out["runs"][6]["verdict"]);
}

#[test]
fn a_copy_of_a_standard_is_no_check() {
    let (mut e, mut p) = batch(json!({ "compounds": drug() }), &levels());
    let list = p["runs"].as_array_mut().unwrap();
    let copy = e.call("open", json!({ "name": "c.csv" }), text(&LEVELS[1].1, |_| 1e-3).as_bytes()).unwrap()["id"].clone();
    list.push(json!({ "id": copy, "role": "check", "amount": 10.0 }));
    list.push(json!({ "id": run(&mut e, "tea", &[(4.0, 450.0)]) }));
    let out = e.call("process", p, &[]).unwrap();
    assert!(says(&out["runs"][5]["verdict"]["reasons"], "holds exactly the same data as the standard s10"), "{}", out["runs"][5]["verdict"]);
    assert_eq!((failed(&out), out["runs"][5]["verdict"]["state"].as_str()), (1, Some("look")));
}

/// Both ways of working out an amount count an internal standard of 0 as not stated.
#[test]
fn an_internal_standard_of_nothing_is_not_stated() {
    let both = |a: f64| [(4.0, a), (7.0, 300.0)];
    let made: Vec<_> = LEVELS.iter().map(|l| both(l.1[0].1)).collect();
    let mut runs: Vec<(&str, &[(f64, f64)], Value)> = LEVELS.iter().zip(&made).map(|(l, p)| (l.0, &p[..], json!({ "role": "standard", "amounts": { "Drug": l.2, "IS": 0.0 } }))).collect();
    let tea = both(450.0);
    runs.push(("tea", &tea, json!({ "amounts": { "IS": 0.0 } })));
    let (mut e, mut p) = batch(with_internal(), &runs);
    let amount = e.call("process", p.clone(), &[]).unwrap()["runs"][4]["amounts"][0]["amount"].as_f64().unwrap();
    assert!((amount - 15.0).abs() < 1e-4);
    (p["run"], p["compound"]) = (p["runs"][4]["id"].clone(), json!("Drug"));
    let told = e.call("explain", p, &[]).unwrap();
    assert_eq!(told["agrees"], true, "{told}");
}
