//! Many runs side by side. The expected numbers come from outside this program: from arithmetic on
//! paper, SciPy, the faults planted in the made-up runs, and C27 read from the wasp runs by hand.
use isocratic_core::{engine::Engine, together::{correlation, cosine, drift, match_peaks, thirty}};
use serde_json::{json, Value};

fn unpack(b: &[u8], points: usize) -> Vec<Vec<f64>> {
    let (mut out, mut last, mut v, mut shift) = (vec![], 0i64, 0u64, 0);
    for x in b {
        v |= u64::from(x & 127) << shift;
        shift += 7;
        if x & 128 == 0 {
            if out.len() % points == 0 { last = 0; }
            last += (v >> 1) as i64 ^ -((v & 1) as i64);
            out.push(last as f64);
            (v, shift) = (0, 0);
        }
    }
    out.chunks(points).map(<[f64]>::to_vec).collect()
}

fn text(start: f64, step: f64, y: &[f64]) -> String {
    y.iter().enumerate().fold(String::from("Time (min),mAU\n"), |s, (i, y)| s + &format!("{:.6},{y}\n", start + step * i as f64))
}

fn open(e: &mut Engine, name: &str, t: &str) -> Value {
    e.call("open", json!({ "name": name }), t.as_bytes()).unwrap()["id"].clone()
}

fn study(e: &mut Engine, ids: &[Value], more: Value) -> Result<Value, String> {
    let mut p = json!({ "method": {}, "runs": ids.iter().map(|i| json!({ "id": i, "role": "unknown" })).collect::<Vec<_>>() });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    e.call("together", p, &[])
}

/// The runs that do not agree, counted from 1, with what is said about them.
fn odd(v: &Value) -> Vec<(usize, Vec<String>)> {
    v["runs"].as_array().unwrap().iter().enumerate().filter(|(_, r)| r["notes"] != json!([])).map(|(i, r)| (i + 1, r["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap().into()).collect())).collect()
}

fn near(got: f64, want: f64, by: f64) {
    assert!((got - want).abs() <= by, "{got}, should be {want}");
}

/// The thirty made-up lots of the design study, and their faults, which were written down first.
fn lots() -> (Engine, Vec<Value>) {
    let mut e = Engine::default();
    let ids = unpack(include_bytes!("fixtures/thirty_lots.bin"), 1201).iter().enumerate().map(|(i, y)| open(&mut e, &format!("{}.csv", i + 1), &text(0.0, 0.02, &y.iter().map(|v| v / 100.0).collect::<Vec<_>>()))).collect();
    (e, ids)
}

#[test]
fn likeness_is_exact() {
    let (x, y) = ([1.0, 2.0, 3.0, 0.0], [2.0, 4.0, 7.0, 1.0]);
    near(cosine(&x, &y).unwrap(), 0.9902586757, 5e-11);
    near(correlation(&x, &y).unwrap(), 0.9759000729, 5e-11);
    // A missing point is left out, and nothing is like nothing.
    near(cosine(&[1.0, 2.0, f64::NAN, 3.0, 0.0], &[2.0, 4.0, 9.0, 7.0, 1.0]).unwrap(), 0.9902586757, 5e-11);
    for (x, y) in [(vec![], vec![]), (vec![0.0; 3], vec![1.0; 3]), (vec![f64::INFINITY, 1.0], vec![0.0, 0.0])] {
        assert_eq!(cosine(&x, &y), None);
    }
    assert_eq!(correlation(&[2.0, 2.0], &[1.0, 3.0]), None);
}

#[test]
fn peaks_pair_up_in_order_and_one_to_one() {
    let x = [(1.0, 1.0), (2.0, 5.0), (3.0, 1.0)];
    // 2.08 is as tall as 2.00 is. 1.96 is nearer, and tiny.
    assert_eq!(match_peaks(&x, &[(1.04, 1.0), (1.96, 0.2), (2.08, 5.0), (3.3, 1.0)], 0.10), [(0, 0), (1, 1)]);
    assert_eq!(match_peaks(&x, &[(1.04, 1.0), (1.93, 0.01), (2.05, 5.0), (3.3, 1.0)], 0.10), [(0, 0), (1, 2)]);
    // Two that would have to cross.
    assert_eq!(match_peaks(&[(1.0, 1.0), (1.05, 1.0)], &[(1.0, 1.0), (1.05, 1.0)], 0.1), [(0, 0), (1, 1)]);
    for (x, y, t) in [(vec![], x.to_vec(), 0.1), (x.to_vec(), vec![], 0.1), (x.to_vec(), x.to_vec(), 0.0), (x.to_vec(), x.to_vec(), f64::NAN)] {
        assert_eq!(match_peaks(&x, &y, t), []);
    }
    // Never two for one, and always in order, whatever comes.
    let mut r = 7u64;
    let mut any = |n: usize| { let mut v: Vec<(f64, f64)> = (0..n).map(|_| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((r >> 40) as f64 / 1e6, (r >> 20 & 1023) as f64) }).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); v };
    for n in 1..60 {
        let (x, y) = (any(n), any(61 - n));
        let m = match_peaks(&x, &y, 0.8);
        assert!(m.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1));
        assert!(m.iter().all(|(a, b)| (x[*a].0 - y[*b].0).abs() <= 0.8));
    }
}

#[test]
fn drift_is_what_scipy_says_and_chance_rarely_passes() {
    // Slope from scipy.stats.theilslopes, chance from the tie-corrected Mann-Kendall formula: S 35, variance 123.
    let v: Vec<(f64, f64)> = [0.0, 1.0, 2.0, 3.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0].into_iter().zip([3.1, 3.0, 3.3, 3.3, 3.5, 3.4, 3.8, 3.7, 3.7, 4.1]).collect();
    let (slope, chance) = drift(&v).unwrap();
    near(slope, 0.1, 1e-12);
    near(chance, 0.002171779655698856, 1e-12);
    assert_eq!(drift(&v[..2]), None);
    assert_eq!(drift(&[(1.0, 1.0), (1.0, 2.0), (1.0, 3.0)]), None);
    assert_eq!(drift(&[(1.0, 4.0), (2.0, 4.0), (3.0, 4.0)]), Some((0.0, 1.0)));
    // Shuffled values have no trend. The page speaks at 0.0033, which should come up about 3 times in 1000.
    let mut r = 99u64;
    let hits = (0..4000).filter(|_| {
        let v: Vec<(f64, f64)> = (0..30).map(|i| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (i as f64, (r >> 30) as f64) }).collect();
        drift(&v).unwrap().1 < 0.0033
    }).count();
    assert!((2..=24).contains(&hits), "{hits} of 4000");
}

#[test]
fn four_planted_faults_are_found_and_nothing_else() {
    let (mut e, ids) = lots();
    let v = study(&mut e, &ids, json!({})).unwrap();
    let found = odd(&v);
    assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), [8, 12, 19, 23], "{found:?}");
    assert_eq!((v["agree"].as_u64(), v["of"].as_u64(), v["judged"].as_bool()), (Some(26), Some(30), Some(true)));
    let note = |r: usize, k: usize| &v["runs"][r - 1]["notes"][k];
    // Planted: a hump at 10.3 min, 0.30 min late, 55% injected, one peak down to 12% and one new.
    assert_eq!(note(8, 0)["kind"], "ground");
    assert!(note(8, 0)["from_min"].as_f64() < Some(10.2) && note(8, 0)["to_min"].as_f64() > Some(10.2));
    near(note(12, 0)["value"].as_f64().unwrap(), 0.30, 0.02);
    near(note(19, 0)["value"].as_f64().unwrap(), 55.0, 3.0);
    let mut own: Vec<f64> = [0, 1].iter().map(|k| note(23, *k)["own_min"].as_f64().unwrap()).collect();
    own.sort_by(f64::total_cmp);
    // 0.11% earlier with every run.
    near(own[0], 14.45 * (1.0 - 0.0011 * 22.0), 0.06);
    near(own[1], 17.8 * (1.0 - 0.0011 * 22.0), 0.06);
    let gone = [0, 1].iter().find_map(|k| note(23, *k)["value"].as_f64()).unwrap();
    near(gone, 12.0, 5.0);
    // The drift that was put in: 0.0011 of 12 min.
    assert_eq!(v["drift"].as_array().unwrap().len(), 1, "{}", v["drift"]);
    near(v["drift"][0]["per_run"].as_f64().unwrap(), -0.0011 * 12.0, 0.001);
}

#[test]
fn chosen_references_decide() {
    let (mut e, ids) = lots();
    // Judged by ten good runs the faults are the same, and the answer says who judged.
    let v = study(&mut e, &ids, json!({ "reference": [1, 2, 3, 4, 5, 6, 7, 9, 10, 11] })).unwrap();
    let found: Vec<usize> = odd(&v).iter().map(|f| f.0).collect();
    assert!([8, 12, 19, 23].iter().all(|r| found.contains(r)), "{found:?}");
    assert_eq!(v["reference"].as_array().unwrap().len(), 10);
    assert_eq!(v["reference_chosen"], true);
    // Four are too few to judge by.
    let v = study(&mut e, &ids, json!({ "reference": [1, 2, 3, 4] })).unwrap();
    assert_eq!(v["judged"], false);
    assert!(v["runs"].as_array().unwrap().iter().all(|r| r["agrees"].is_null()));
    assert!(study(&mut e, &ids, json!({ "reference": [99] })).unwrap_err().contains("99"));
    let v = study(&mut e, &ids, json!({ "reference": [] })).unwrap();
    assert!(v["verdict"].as_str().unwrap().contains("nothing to compare with"), "{}", v["verdict"]);
}

const WASP: (f64, f64, usize) = (25.0, 0.032 / 3.0, 2344);

/// The time of C27 in ten wasp runs, read from the traces by the study. Two injections failed.
const C27: [Option<f64>; 10] = [Some(31.2044), Some(31.2365), Some(31.2270), None, None, Some(31.1542), Some(31.1287), Some(31.3093), Some(31.2264), Some(31.6065)];

#[test]
fn real_runs_line_up_on_a_peak_nobody_named() {
    let runs = unpack(include_bytes!("fixtures/wasps.bin"), WASP.2);
    let mut e = Engine::default();
    let ids: Vec<Value> = runs.iter().enumerate().map(|(i, y)| open(&mut e, &format!("{i}.csv"), &text(WASP.0, WASP.1, y))).collect();
    let v = study(&mut e, &ids, json!({})).unwrap();
    let mut at = vec![];
    for (r, c27) in v["runs"].as_array().unwrap().iter().zip(C27) {
        assert_eq!(r["lined_up"], c27.is_some(), "{} {} {}", r["name"], r["best_match"], r["mirror_match"]);
        if let Some(t) = c27 {
            at.push(r["at"].as_f64().unwrap() + r["by"].as_f64().unwrap() * t);
        }
    }
    let (low, high) = at.iter().fold((f64::MAX, f64::MIN), |r, t| (r.0.min(*t), r.1.max(*t)));
    // 0.48 min apart as recorded.
    assert!(high - low < 0.06, "{at:?}");

    // The same runs with one turned back to front: it has the same peaks, and matches nothing.
    let mut turned = runs[0].clone();
    turned.reverse();
    let mut ids: Vec<Value> = ids.into_iter().enumerate().filter(|(i, _)| C27[*i].is_some()).map(|(_, v)| v).collect();
    ids.push(open(&mut e, "turned.csv", &text(WASP.0, WASP.1, &turned)));
    let v = study(&mut e, &ids, json!({})).unwrap();
    let last = &v["runs"][8];
    assert_eq!(last["lined_up"], false, "{} {}", last["best_match"], last["mirror_match"]);
    assert_eq!(last["notes"][0]["kind"], "apart");
}

#[test]
fn same_peak_same_row() {
    let (mut e, ids) = lots();
    let v = study(&mut e, &ids, json!({})).unwrap();
    let peaks = v["peaks"].as_array().unwrap();
    // Each peak of a run stands in one row at most, and each row has a place for every run.
    let mut seen = std::collections::HashSet::new();
    for p in peaks {
        let cells = p["cells"].as_array().unwrap();
        assert_eq!(cells.len(), 30);
        assert_eq!(cells.iter().filter(|c| !c.is_null()).count() as u64, p["found_in"].as_u64().unwrap());
        for (r, c) in cells.iter().enumerate().filter(|(_, c)| !c.is_null()) {
            assert!(seen.insert((r, c["peak"].as_u64())), "one peak in two rows");
        }
    }
    // The new peak of run 23 has a row to itself.
    assert!(peaks.iter().any(|p| p["found_in"] == 1 && !p["cells"][22].is_null() && (p["at_min"].as_f64().unwrap() - 14.22).abs() < 0.05));
}

#[test]
fn the_same_run_again_and_a_stronger_one_agree() {
    let mut e = Engine::default();
    let t = &thirty()[0].1;
    let mut ids: Vec<Value> = (0..6).map(|i| open(&mut e, &format!("{i}.csv"), t)).collect();
    let v = study(&mut e, &ids, json!({})).unwrap();
    assert_eq!(odd(&v), []);
    assert!(v["verdict"].as_str().unwrap().starts_with("All 6 runs agree"), "{}", v["verdict"]);
    near(v["runs"][3]["cosine"].as_f64().unwrap(), 1.0, 1e-9);
    // A detector whose zero sits elsewhere is no difference. An empty run is.
    let up: String = t.lines().enumerate().map(|(i, l)| if i == 0 { format!("{l}\n") } else { let (a, b) = l.split_once(',').unwrap(); format!("{a},{}\n", b.parse::<f64>().unwrap() + 40.0) }).collect();
    ids.push(open(&mut e, "up.csv", &up));
    ids.push(open(&mut e, "empty.csv", &text(0.0, 0.008, &(0..2251).map(|i| (i * 7919 % 13) as f64 * 0.01).collect::<Vec<_>>())));
    let v = study(&mut e, &ids, json!({})).unwrap();
    let found = odd(&v);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 8);
    assert_eq!(v["runs"][7]["lined_up"], false);
}

#[test]
fn nonsense_is_refused_or_survived() {
    let mut e = Engine::default();
    let good: Vec<Value> = thirty()[..6].iter().map(|(n, t)| open(&mut e, n, t)).collect();
    assert!(study(&mut e, &good[..1], json!({})).is_err());
    assert!(study(&mut e, &[], json!({})).is_err());
    assert!(e.call("together", json!({}), &[]).is_err());
    assert!(e.call("together", json!({ "runs": "all" }), &[]).is_err());
    assert!(e.call("together", json!({ "runs": [{ "id": 77 }, { "id": 78 }] }), &[]).is_err());
    assert!(study(&mut e, &vec![good[0].clone(); 2001], json!({})).unwrap_err().contains("too many"));
    for (a, b) in [(5.0, 5.0), (9.0, 3.0), (100.0, 200.0)] {
        assert!(study(&mut e, &good, json!({ "method": { "integration": { "from_min": a, "to_min": b } } })).is_err(), "{a} to {b}");
    }
    // Short, flat, silent, shifted out of reach, one third as long: the good runs are still judged alike.
    let half: String = thirty()[7].1.lines().take(900).map(|l| format!("{l}\n")).collect();
    for (name, t) in [
        ("short", text(3.0, 0.5, &[1.0, 2.0, 1.0, 0.0, 3.0].repeat(12))),
        ("flat", text(0.0, 0.01, &vec![5.0; 1800])),
        ("zero", text(0.0, 0.01, &vec![0.0; 1800])),
        ("far", text(900.0, 0.01, &(0..1800).map(|i| (i % 100) as f64).collect::<Vec<_>>())),
        ("half", half),
        ("huge", text(0.0, 0.01, &(0..1800).map(|i| if i % 300 == 5 { 1e300 } else { -1e300 }).collect::<Vec<_>>())),
    ] {
        let mut ids = good.clone();
        ids.push(open(&mut e, &format!("{name}.csv"), &t));
        let v = study(&mut e, &ids, json!({})).unwrap_or_else(|x| panic!("{name}: {x}"));
        assert!(v["runs"].as_array().unwrap()[..6].iter().all(|r| r["agrees"] == true), "{name}: {:?}", odd(&v));
        assert!(!v.to_string().contains("NaN"), "{name}");
    }
    // Settings that make no sense are as good as none.
    for more in [json!({ "reach_min": -1 }), json!({ "reach_min": 1e300 }), json!({ "reach_min": "far" }), json!({ "stretch": 3 }), json!({ "reference": 5 })] {
        assert!(study(&mut e, &good, more.clone()).is_ok(), "{more}");
    }
}

#[test]
fn blanks_are_shown_and_never_judged() {
    let mut e = Engine::default();
    let ids: Vec<Value> = thirty()[..7].iter().map(|(n, t)| open(&mut e, n, t)).collect();
    let blank = open(&mut e, "blank.csv", &text(0.0, 0.008, &(0..2251).map(|i| (i * 7919 % 13) as f64 * 0.01).collect::<Vec<_>>()));
    let mut runs: Vec<Value> = ids.iter().map(|i| json!({ "id": i })).collect();
    runs.push(json!({ "id": blank, "role": "blank" }));
    let v = e.call("together", json!({ "runs": runs }), &[]).unwrap();
    assert_eq!((v["of"].as_u64(), v["blanks"].as_u64()), (Some(7), Some(1)));
    assert_eq!(v["runs"][7]["notes"], json!([]));
    assert_eq!(v["runs"][7]["agrees"], json!(null));
}

#[test]
fn the_built_in_demo_gets_no_false_verdict() {
    let mut e = Engine::default();
    let d = e.call("demo", json!({}), &[]).unwrap();
    let runs: Vec<Value> = d["runs"].as_array().unwrap().iter().map(|r| json!({ "id": r["run"]["id"], "role": r["role"] })).collect();
    let v = e.call("together", json!({ "runs": runs }), &[]).unwrap();
    for r in v["runs"].as_array().unwrap() { eprintln!("{} {} {} {} {}", r["file"], r["role"], r["lined_up"], r["alike"], r["notes"]); }
    // Four drinks and two checks: too different to say what is usual, and that is what it says.
    assert_eq!(v["judged"], false);
    assert_eq!((v["of"].as_u64(), v["blanks"].as_u64(), v["standards"].as_u64()), (Some(7), Some(1), Some(6)));
    let rows = v["runs"].as_array().unwrap();
    assert!(rows.iter().filter(|r| r["role"] == "standard").all(|r| r["lined_up"] == true && r["notes"] == json!([])), "{:?}", odd(&v));
    // Judged by the six standards, both checks are as usual.
    let chosen: Vec<&Value> = runs.iter().filter(|r| r["role"] == "standard").map(|r| &r["id"]).collect();
    let v = e.call("together", json!({ "runs": runs, "reference": chosen }), &[]).unwrap();
    assert_eq!(v["judged"], true);
    for r in v["runs"].as_array().unwrap().iter().filter(|r| r["role"] == "check") {
        assert_eq!(r["notes"], json!([]), "{r}");
    }
}
