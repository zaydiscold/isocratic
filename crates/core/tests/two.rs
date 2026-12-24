//! Two runs peak by peak. What is planted in every pair is known, down to the area.
use isocratic_core::engine::Engine;
use serde_json::{json, Value};

/// Peaks as time, area and sigma, in a trace with noise that is the same each time.
fn trace(peaks: &[(f64, f64, f64)], noise: f64, seed: u64, unit: &str, scale: f64) -> String {
    let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut even = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 11) as f64 / (1u64 << 53) as f64 };
    for _ in 0..20 { even(); }
    let mut out = format!("min,{unit}\n");
    for i in 0..=4000 {
        let t = i as f64 * 0.005;
        let n = (0..12).map(|_| even()).sum::<f64>() - 6.0;
        let y: f64 = peaks.iter().map(|(c, a, w)| a / 60.0 / w / 2.506_628_274_631 * (-0.5 * ((t - c) / w).powi(2)).exp()).sum();
        out += &format!("{t:.4},{:.7}\n", scale * (1.0 + 0.05 * t + y + noise * n));
    }
    out
}

const USUAL: [(f64, f64, f64); 7] = [(3.0, 90.0, 0.05), (4.7, 400.0, 0.05), (6.1, 55.0, 0.055), (8.8, 2500.0, 0.06), (11.2, 140.0, 0.06), (13.9, 75.0, 0.065), (17.0, 310.0, 0.07)];

fn pair(first: &str, second: &str, more: Value) -> Result<Value, String> {
    let mut e = Engine::default();
    let a = e.call("open", json!({ "name": "First.csv" }), first.as_bytes())?["id"].clone();
    let b = e.call("open", json!({ "name": "Second.csv" }), second.as_bytes())?["id"].clone();
    let mut p = json!({ "runs": [{ "id": a }, { "id": b }] });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    e.call("two", p, &[])
}
fn usual(change: impl Fn(&mut Vec<(f64, f64, f64)>)) -> Value {
    let mut other = USUAL.to_vec();
    change(&mut other);
    pair(&trace(&USUAL, 0.02, 1, "mAU", 1.0), &trace(&other, 0.02, 2, "mAU", 1.0), json!({})).unwrap()
}
/// What is remarked on: kind and time.
fn told(v: &Value) -> Vec<(String, f64)> {
    v["peaks"].as_array().unwrap().iter().filter(|p| p["kind"] != "same").map(|p| (p["kind"].as_str().unwrap().into(), (p["at_min"].as_f64().unwrap() * 10.0).round() / 10.0)).collect()
}
fn one(kind: &str, at: f64) -> Vec<(String, f64)> { vec![(kind.into(), at)] }
fn num(v: &Value) -> f64 { v.as_f64().unwrap_or_else(|| panic!("{v} is no number")) }

#[test]
fn the_same_sample_twice_shows_nothing() {
    let v = usual(|_| ());
    assert_eq!(told(&v), vec![], "{}", v["verdict"]);
    assert_eq!(v["verdict"], "No difference found in 7 peaks.");
    assert_eq!(v["notes"], json!([]));
    assert!(num(&v["late_min"]).abs() < 0.003 && num(&v["alike"]) > 0.98);
}

#[test]
fn a_run_against_itself_is_exactly_the_same() {
    let t = trace(&USUAL, 0.02, 1, "mAU", 1.0);
    let v = pair(&t, &t, json!({ "over_percent": 0 })).unwrap();
    assert!(told(&v).is_empty() && v["peaks"].as_array().unwrap().iter().all(|p| p["change_percent"] == 0.0 && p["late_min"] == 0.0), "{v}");
}

#[test]
fn late_and_stretched_runs_are_laid_on_each_other() {
    for (late, by) in [(0.15, 1.0), (-0.4, 1.0), (1.2, 1.0), (0.0, 1.03), (0.3, 0.97), (-0.2, 1.05)] {
        let v = usual(|p| p.iter_mut().for_each(|p| p.0 = p.0 * by + late));
        assert_eq!(told(&v), vec![], "{late} {by}: {} {}", v["verdict"], v["notes"]);
        assert!((num(&v["late_min"]) - (10.0 * by + late - 10.0)).abs() < 0.02, "{late} {by}: {}", v["late_min"]);
        assert!((num(&v["stretch_percent"]) - 100.0 * (by - 1.0)).abs() < 0.15, "{late} {by}: {}", v["stretch_percent"]);
    }
}

#[test]
fn new_gone_more_and_less() {
    assert_eq!(told(&usual(|p| p.push((9.9, 40.0, 0.06)))), one("new", 9.9));
    assert_eq!(told(&usual(|p| { p.remove(4); })), one("gone", 11.2));
    let v = usual(|p| p[4].1 *= 1.3);
    assert_eq!(told(&v), one("more", 11.2));
    let row = v["peaks"].as_array().unwrap().iter().find(|p| p["kind"] == "more").unwrap();
    assert!((num(&row["change_percent"]) - 30.0).abs() < 1.5, "{row}");
    assert_eq!(told(&usual(|p| p[1].1 *= 0.8)), one("less", 4.7));
    // Heat stress: the main peak loses 4 %, which is said when it is asked for.
    let stress = |p: &mut Vec<(f64, f64, f64)>| { p[3].1 *= 0.96; p.push((7.6, 100.0, 0.06)); p.iter_mut().for_each(|p| p.0 += 0.15); };
    assert_eq!(told(&usual(stress)), one("new", 7.6));
    let mut other = USUAL.to_vec();
    stress(&mut other);
    let v = pair(&trace(&USUAL, 0.02, 1, "mAU", 1.0), &trace(&other, 0.02, 2, "mAU", 1.0), json!({ "over_percent": 3 })).unwrap();
    assert!(told(&v).contains(&("less".into(), 8.8)) && told(&v).contains(&("new".into(), 7.6)), "{}", v["verdict"]);
}

#[test]
fn a_larger_injection_is_not_seven_differences() {
    let v = usual(|p| { p.iter_mut().for_each(|p| p.1 *= 1.4); p[4].1 *= 0.5; });
    assert_eq!(told(&v), one("less", 11.2), "{}", v["verdict"]);
    assert!(v["facts"].to_string().contains("40% larger") && v["size_taken_out"] == true, "{}", v["facts"]);
    let mut other = USUAL.to_vec();
    other.iter_mut().for_each(|p| p.1 *= 1.4);
    let v = pair(&trace(&USUAL, 0.02, 1, "mAU", 1.0), &trace(&other, 0.02, 2, "mAU", 1.0), json!({ "same_size": false })).unwrap();
    assert_eq!(told(&v).iter().filter(|t| t.0 == "more").count(), 7, "{}", v["verdict"]);
}

#[test]
fn units_that_do_not_compare_are_said_and_not_called_a_change() {
    let v = pair(&trace(&USUAL, 0.02, 1, "mAU", 1.0), &trace(&USUAL, 0.02, 2, "pA", 0.001), json!({})).unwrap();
    assert_eq!(told(&v), vec![], "{}", v["verdict"]);
    assert!(v["notes"].to_string().contains("pA") && v["peaks"][0]["change_percent"].is_null(), "{}", v["notes"]);
    // AU and mAU are the same thing, a thousand apart.
    let v = pair(&trace(&USUAL, 0.02, 1, "mAU", 1.0), &trace(&USUAL, 0.02, 2, "AU", 0.001), json!({})).unwrap();
    assert_eq!(told(&v), vec![], "{}", v["verdict"]);
    assert!(num(&v["peaks"][3]["change_percent"]).abs() < 1.0, "{}", v["peaks"][3]);
}

#[test]
fn a_peak_that_may_be_hidden_is_not_called_gone() {
    // It slid under the main peak, or it is too small for the noise of the other run.
    let v = usual(|p| p[2] = (8.82, 55.0, 0.055));
    assert!(told(&v).iter().any(|t| t.1 == 6.1 && t.0 == "gone"), "{}", v["verdict"]);
    let mut close = USUAL.to_vec();
    close.push((9.02, 160.0, 0.06));
    let v = pair(&trace(&close, 0.02, 1, "mAU", 1.0), &trace(&USUAL.map(|p| if p.0 == 8.8 { (8.8, 2660.0, 0.10) } else { p }), 0.02, 2, "mAU", 1.0), json!({})).unwrap();
    assert!(!told(&v).iter().any(|t| t.0 == "gone"), "{} {:?}", v["verdict"], told(&v));
    let mut small = USUAL.to_vec();
    small.push((15.4, 1.6, 0.06));
    let v = pair(&trace(&small, 0.01, 1, "mAU", 1.0), &trace(&USUAL, 0.2, 2, "mAU", 1.0), json!({})).unwrap();
    assert!(!told(&v).iter().any(|t| t.0 == "gone"), "{} {:?}", v["verdict"], told(&v));
}

#[test]
fn strangers_and_empty_runs() {
    let v = usual(|p| *p = vec![(2.1, 700.0, 0.05), (5.4, 90.0, 0.05), (7.35, 1200.0, 0.06), (10.1, 60.0, 0.06), (15.2, 900.0, 0.07)]);
    assert!(v["lined_up"] == false && v["notes"][0].as_str().unwrap().contains("too unlike"), "{} {}", v["alike"], v["notes"]);
    let v = usual(|p| p.clear());
    assert!(v["verdict"].as_str().unwrap().starts_with("No peak was found in Second"), "{}", v["verdict"]);
    let t = trace(&USUAL, 0.02, 1, "mAU", 1.0);
    assert!(pair(&t, &t.replacen("min,mAU", "ml,mAU", 1), json!({})).unwrap_err().contains("no scale in common"));
    assert!(pair(&t, &t, json!({ "colour": 1 })).unwrap_err().contains("colour"));
    assert!(pair(&t, &t, json!({ "over_percent": -4 })).is_err());
    let mut e = Engine::default();
    assert!(e.call("two", json!({ "runs": [{ "id": 0 }] }), &[]).is_err());
}

/// Every example pair: each planted change of more than 5 % is found and nothing else is.
#[test]
fn the_examples_tell_what_was_planted() {
    let mut e = Engine::default();
    let list = e.call("two_demos", json!({}), &[]).unwrap();
    assert!(list.as_array().unwrap().len() >= 5);
    for d in list.as_array().unwrap() {
        let d = e.call("two_demo", json!({ "name": d["name"] }), &[]).unwrap();
        let ids: Vec<Value> = d["runs"].as_array().unwrap().iter().map(|r| json!({ "id": e.call("open", json!({ "name": r["name"] }), r["text"].as_str().unwrap().as_bytes()).unwrap()["id"] })).collect();
        let v = e.call("two", json!({ "method": { "compounds": d["compounds"] }, "runs": ids, "traces": true }), &[]).unwrap();
        println!("{}\n  {}\n  {}", d["name"], v["verdict"], v["notes"]);
        let load = num(&v["size"]);
        for t in d["truth"].as_array().unwrap() {
            let row = v["peaks"].as_array().unwrap().iter().find(|p| p["name"] == t["name"]).unwrap_or_else(|| panic!("{}: {} not found", d["name"], t["name"]));
            let (x, y) = (num(&t["reference"]), num(&t["run"]) / load);
            let want = if x == 0.0 { "new" } else if y == 0.0 { "gone" } else if y / x > 1.055 { "more" } else if y / x < 0.945 { "less" } else { "same" };
            assert_eq!(row["kind"], want, "{}: {} {x} {y} {row}", d["name"], t["name"]);
        }
        assert_eq!(v["peaks"].as_array().unwrap().len(), d["truth"].as_array().unwrap().len(), "{}: {}", d["name"], v["verdict"]);
        assert_eq!(v["trace"][0].as_array().unwrap().len(), v["grid"]["points"].as_u64().unwrap() as usize);
    }
}
