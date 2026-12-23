//! Planning a gradient. The times to hit come from a second program that solves the same equation
//! step by step, with SciPy, and the widths from a chain of 300 mixing cells (docs/plan.md).
use isocratic_core::{engine::Engine, plan::*};
use serde_json::{json, Value};

const RAMP: [[f64; 2]; 2] = [[0.0, 0.05], [10.0, 0.95]];
const STAIRS: [[f64; 2]; 5] = [[0.0, 0.05], [2.0, 0.05], [6.0, 0.35], [9.0, 0.35], [14.0, 0.9]];
fn hold(ln_kw: f64, steep: f64, bend: f64) -> Hold {
    Hold { ln_kw, steep, bend }
}

#[test]
fn times_agree_with_a_solution_step_by_step() {
    for (program, h, want) in [
        (&RAMP[..], hold(4.0, 10.0, 0.0), 5.582212), (&RAMP, hold(6.0, 14.0, 0.0), 6.189746), (&RAMP, hold(7.0, 22.0, 1.5), 9.392775),
        (&RAMP, hold(9.0, 30.0, 2.0), 12.360706), (&RAMP, hold(1.0, 8.0, 0.0), 2.566029), (&STAIRS, hold(4.0, 10.0, 0.0), 8.042367), (&STAIRS, hold(7.0, 22.0, 1.5), 14.209927),
    ] {
        let got = leaves(program, 1.0, 0.8, &h).unwrap().at;
        assert!((got - want).abs() < 2e-6, "{h:?}: {got}, not {want}");
    }
}

#[test]
fn widths_agree_with_a_chain_of_mixing_cells() {
    let h = hold(4.0, 10.0, 0.0);
    let s = sigma(&leaves(&RAMP, 1.0, 0.0, &h).unwrap(), 1.0, 300.0, &h);
    assert!((s / 0.09334 - 1.0).abs() < 0.01, "{s}");
}

/// A mixture that is held as the bent model says, and what two or three gradients would show.
const MIX: [(&str, f64, f64); 5] = [("A", 5.2, 24.0), ("B", 6.0, 25.0), ("C", 6.4, 22.0), ("D", 7.8, 26.0), ("E", 8.4, 24.0)];
fn seen(programs: &[Vec<[f64; 2]>], swap: bool) -> Value {
    let part = |p: &Vec<[f64; 2]>| p.iter().map(|q| [q[0], q[1] / 100.0]).collect::<Vec<_>>();
    let mut rows: Vec<(String, Vec<f64>, Vec<f64>)> = MIX.iter().map(|(n, w, s)| {
        let h = hold(*w, *s, 1.3);
        let e: Vec<Exit> = programs.iter().map(|p| leaves(&part(p), 1.0, 0.8, &h).unwrap()).collect();
        (n.to_string(), e.iter().map(|e| e.at).collect(), e.iter().map(|e| sigma(e, 1.0, 12_000.0, &h) * 2.354820045).collect())
    }).collect();
    if swap {
        let t = rows[0].1[2];
        rows[0].1[2] = rows[3].1[2];
        rows[3].1[2] = t;
    }
    json!({ "dead_min": 1.0, "dwell_min": 0.8, "goal": 1.5,
        "runs": programs.iter().enumerate().map(|(i, p)| json!({ "name": format!("run {i}"), "program": p })).collect::<Vec<_>>(),
        "compounds": rows.iter().map(|(n, t, w)| json!({ "name": n, "at_min": t, "width_half_min": w })).collect::<Vec<_>>() })
}
fn scouting() -> Vec<Vec<[f64; 2]>> {
    vec![vec![[0.0, 5.0], [5.0, 95.0]], vec![[0.0, 5.0], [15.0, 95.0]], vec![[0.0, 25.0], [12.0, 95.0]]]
}
fn ask(plan: Value, map: Value) -> Result<Value, String> {
    Engine::default().call("plan", json!({ "plan": plan, "map": map }), &[])
}

#[test]
fn a_new_gradient_is_foretold() {
    let mut plan = seen(&scouting(), false);
    plan["try"] = json!([[0.0, 15.0], [10.0, 95.0]]);
    let out = ask(plan, Value::Null).unwrap();
    for p in out["try"]["peaks"].as_array().unwrap() {
        let (_, w, s) = MIX.iter().find(|m| m.0 == p["name"]).unwrap();
        assert_eq!(out["model"], "bent");
        let truth = leaves(&[[0.0, 0.15], [10.0, 0.95]], 1.0, 0.8, &hold(*w, *s, 1.3)).unwrap().at;
        assert!((p["at_min"].as_f64().unwrap() - truth).abs() < 1e-3, "{p} should be {truth}");
        assert!((p["other_model_min"].as_f64().unwrap() / truth - 1.0).abs() < 0.02, "{p} should be near {truth}");
    }
    assert_eq!(out["doubtful"], false, "{out}");
    assert!(out["compounds"].as_array().unwrap().iter().all(|c| c["off_percent"].as_f64().unwrap() < 0.01));
}

#[test]
fn a_wrong_match_shows_with_three_runs_and_nothing_is_called_safe() {
    let map = json!({ "minutes": [4.0, 30.0], "start": [5.0, 35.0], "end": 95.0 });
    let good = ask(seen(&scouting(), false), map.clone()).unwrap();
    assert!(good["map"]["words"].as_array().unwrap().iter().any(|w| w == "safe"), "{}", good["map"]["words"]);
    let f = &good["map"]["fastest"];
    assert!(f["resolution"].as_f64().unwrap() >= 1.5 && f["last_min"].as_f64() <= good["map"]["roomiest"]["last_min"].as_f64());
    let bad = ask(seen(&scouting(), true), map).unwrap();
    assert_eq!(bad["doubtful"], true, "{}", bad["compounds"]);
    assert!(bad["compounds"].to_string().contains("belongs to another compound"));
    assert!(!bad["map"]["words"].as_array().unwrap().iter().any(|w| w == "safe"));
    assert_eq!(bad["map"]["fastest"], Value::Null);
}

#[test]
fn far_from_what_was_run_nothing_is_safe() {
    let out = ask(seen(&scouting(), false), json!({ "minutes": [0.5, 300.0], "start": [5.0, 20.0], "end": 95.0 })).unwrap();
    let words = out["map"]["words"].as_array().unwrap();
    assert_eq!((&words[0], &words[30]), (&json!("beyond"), &json!("beyond")));
}

#[test]
fn what_is_missing_is_asked_for_and_never_guessed() {
    let no = |edit: &dyn Fn(&mut Value), part: &str| { let mut p = seen(&scouting(), false); edit(&mut p); let e = ask(p, Value::Null).unwrap_err(); assert!(e.contains(part), "{e}") };
    no(&|p| p["dwell_min"] = Value::Null, "dwell time");
    no(&|p| p["dead_min"] = json!(0), "dead time");
    no(&|p| p["runs"][1]["program"] = json!([[5.0, 5.0], [0.0, 95.0]]), "minutes must go up");
    no(&|p| p["runs"][1]["program"] = json!([[0.0, 5.0], [5.0, 195.0]]), "between 0 and 100");
    no(&|p| for i in 1..3 { p["runs"][i]["program"] = p["runs"][0]["program"].clone() }, "same gradient");
    no(&|p| p["compounds"][0]["at_min"] = json!([3.0]), "one time for every run");
    let mut p = seen(&scouting(), false);
    p["compounds"][0]["at_min"] = json!([3.0, null, null]);
    p["compounds"][1]["at_min"] = json!([0.9, 3.0, 3.0]);
    let out = ask(p, Value::Null).unwrap();
    assert!(out["compounds"][0]["problem"].as_str().unwrap().contains("fewer than two"));
    assert!(out["compounds"][1]["problem"].as_str().unwrap().contains("nothing holds it"));
    assert!(out["notes"].to_string().contains("Not in the plan: A, B"));
}

#[test]
fn the_map_finds_its_own_edges() {
    let out = ask(seen(&scouting(), false), json!({})).unwrap();
    let (m, words) = (&out["map"], out["map"]["words"].as_array().unwrap());
    assert_eq!((m["end"].as_f64(), m["start"][0].as_f64(), m["start"][14].as_f64()), (Some(95.0), Some(5.0), Some(35.0)));
    // From half as steep again as the steepest run (18% a minute) to that much gentler than the gentlest.
    assert_eq!(m["minutes"][0], 3.3);
    assert!(words.iter().filter(|w| *w == "safe").count() > 20, "{words:?}");
}

#[test]
fn what_leaves_during_the_first_hold_is_left_out() {
    let mut p = seen(&[vec![[0.0, 5.0], [3.0, 5.0], [8.0, 95.0]], vec![[0.0, 5.0], [3.0, 5.0], [18.0, 95.0]]], false);
    p["compounds"][0]["at_min"] = json!([2.5, 2.5]);
    assert!(ask(p, Value::Null).unwrap()["compounds"][0]["problem"].as_str().unwrap().contains("before any gradient reaches it"));
}

#[test]
fn two_runs_say_what_they_cannot_show() {
    let out = ask(seen(&scouting()[..2], false), Value::Null).unwrap();
    assert!(out["notes"].to_string().contains("cannot be noticed"));
    // Unless no compound could move like that at all.
    let mut p = seen(&scouting()[..2], false);
    p["compounds"][0]["at_min"] = json!([2.1, 3.4]);
    let out = ask(p, Value::Null).unwrap();
    assert!(out["doubtful"] == true && out["compounds"][0]["notes"].to_string().contains("Neither model fits"), "{}", out["compounds"][0]);
}

#[test]
fn peaks_are_matched_by_their_share_and_order() {
    // The third and fourth change places in the second run.
    let runs = json!([[[2.0, 100.0], [3.0, 300.0], [4.0, 50.0], [5.0, 700.0]], [[4.0, 110.0], [6.0, 310.0], [8.0, 690.0], [9.0, 52.0]]]);
    let runs: Vec<Vec<Value>> = serde_json::from_value::<Vec<Vec<[f64; 2]>>>(runs).unwrap().iter().map(|r| r.iter().map(|p| json!({ "at_min": p[0], "area": p[1] })).collect()).collect();
    let out = Engine::default().call("plan_match", json!({ "runs": runs }), &[]).unwrap();
    assert_eq!(out["rows"].as_array().unwrap().iter().map(|r| r["peaks"].clone()).collect::<Vec<_>>(), [json!([0, 0]), json!([1, 1]), json!([2, 3]), json!([3, 2])]);
}

/// The peaks of a run given as text, as the engine finds them.
fn found(e: &mut Engine, text: &Value) -> Vec<Value> {
    let run = e.call("open", json!({ "name": "a.csv" }), text.as_str().unwrap().as_bytes()).unwrap();
    let v = e.call("process", json!({ "method": {}, "runs": [{ "id": run["id"] }] }), &[]).unwrap();
    v["runs"][0]["peaks"].as_array().unwrap().iter().filter(|p| p["retention_min"].as_f64().unwrap() > 1.05).cloned().collect()
}

#[test]
fn from_three_files_to_a_gradient_that_holds_when_it_is_run() {
    let mut e = Engine::default();
    let d = e.call("plan_demo", json!({}), &[]).unwrap();
    let runs: Vec<Vec<Value>> = d["runs"].as_array().unwrap().iter().map(|r| found(&mut e, &r["text"])).collect();
    let spots: Vec<Vec<Value>> = runs.iter().map(|r| r.iter().map(|p| json!({ "at_min": p["retention_min"], "area": p["area"] })).collect()).collect();
    let rows = e.call("plan_match", json!({ "runs": spots }), &[]).unwrap()["rows"].as_array().unwrap().clone();
    let of = |row: &Value, k: &str| row["peaks"].as_array().unwrap().iter().zip(&runs).map(|(p, r)| p.as_u64().map_or(Value::Null, |p| r[p as usize][k].clone())).collect::<Vec<_>>();
    let plan = json!({ "dead_min": d["dead_min"], "dwell_min": d["dwell_min"],
        "runs": d["runs"].as_array().unwrap().iter().map(|r| json!({ "name": r["name"], "program": r["program"] })).collect::<Vec<_>>(),
        "compounds": rows.iter().enumerate().map(|(i, r)| json!({ "name": i.to_string(), "at_min": of(r, "retention_min"), "width_half_min": of(r, "width_half_min") })).collect::<Vec<_>>() });
    let out = e.call("plan", json!({ "plan": plan, "map": {} }), &[]).unwrap();
    assert_eq!(rows.len(), 8);
    assert_eq!(out["doubtful"], false);
    for which in ["fastest", "roomiest"] {
        let c = &out["map"][which];
        let real = e.call("plan_demo", json!({ "program": c["program"] }), &[]).unwrap();
        let peaks = found(&mut e, &real["runs"][0]["text"]);
        assert_eq!(peaks.len(), 8, "{which}");
        assert!(peaks[1..].iter().all(|p| p["resolution"].as_f64().unwrap() >= 1.5), "{which}");
        for (p, q) in peaks.iter().zip(c["peaks"].as_array().unwrap()) {
            assert!((p["retention_min"].as_f64().unwrap() / q["at_min"].as_f64().unwrap() - 1.0).abs() < 0.03, "{which}: {} for {}", p["retention_min"], q["at_min"]);
        }
    }
}
