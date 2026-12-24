//! Files for other programs. SciPy, ncdump, openpyxl and LibreOffice have read them too: see docs/export.md.
use isocratic_core::engine::Engine;
use serde_json::{json, Value};

fn text(peaks: &[(f64, f64)]) -> String {
    let mut t = String::from("Time (min),Signal (mAU)\n");
    for i in 0..=2000 {
        let x = i as f64 * 0.005;
        let y: f64 = peaks.iter().map(|(c, a)| a / (0.05 * (2.0 * std::f64::consts::PI).sqrt() * 60.0) * (-0.5 * ((x - c) / 0.05).powi(2)).exp()).sum();
        t += &format!("{x:.4},{y:.9}\n");
    }
    t
}

fn open(e: &mut Engine, name: &str, body: &[u8]) -> Value {
    e.call("open", json!({ "name": name }), body).unwrap()
}

fn bytes(s: &str) -> Vec<u8> {
    let v: Vec<u32> = s.bytes().filter(|c| *c != b'=').map(|c| b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|l| *l == c).unwrap() as u32).collect();
    v.chunks(4).flat_map(|c| { let n = c.iter().enumerate().fold(0, |n, (i, v)| n | v << (18 - 6 * i)); n.to_be_bytes()[1..c.len()].to_vec() }).collect()
}

fn files(e: &mut Engine, kind: &str, p: &Value) -> Vec<(String, Vec<u8>)> {
    let mut p = p.clone();
    p["kind"] = json!(kind);
    let out = e.call("export", p, &[]).unwrap();
    out["files"].as_array().unwrap().iter().map(|f| (f["name"].as_str().unwrap().into(), bytes(f["data"].as_str().unwrap()))).collect()
}

/// The parts of a zip archive by name, unpacked.
fn parts(b: &[u8]) -> Vec<(String, String)> {
    let n = |at: usize, len: usize| b[at..at + len].iter().rev().fold(0usize, |n, v| n << 8 | *v as usize);
    let (mut at, mut out) = (0, vec![]);
    while b[at..].starts_with(b"PK\x03\x04") {
        let (packed, size, name) = (n(at + 18, 4), n(at + 22, 4), n(at + 26, 2));
        let body = miniz_oxide::inflate::decompress_to_vec(&b[at + 30 + name..at + 30 + name + packed]).unwrap();
        assert_eq!(body.len(), size);
        out.push((String::from_utf8(b[at + 30..at + 30 + name].to_vec()).unwrap(), String::from_utf8(body).unwrap()));
        at += 30 + name + packed;
    }
    out
}

/// The check from the study: areas 10.2, 20.1, 50.6 and 99.7 for 1, 2, 5 and 10, no weighting.
fn sequence(e: &mut Engine) -> Value {
    let mut runs: Vec<Value> = [(1.0, 10.2), (2.0, 20.1), (5.0, 50.6), (10.0, 99.7)].iter().map(|(x, a)| json!({ "id": open(e, &format!("s{x}.csv"), text(&[(4.0, *a)]).as_bytes())["id"], "role": "standard", "amount": x })).collect();
    for (name, a) in [("=ba_1", 14.477198), ("+1&<\"x\">", 23.489283), ("-3", 276.9294)] {
        runs.push(json!({ "id": open(e, "u.csv", text(&[(4.0, a)]).as_bytes())["id"], "sample": name }));
    }
    json!({ "method": { "compounds": [{ "name": "Drug", "retention_min": 4.0, "window_min": 0.2 }], "calibration": { "weight": "none", "unit": "mg/L" } }, "runs": runs })
}

#[test]
fn an_aia_file_comes_back_the_same() {
    let real: &[u8] = include_bytes!("fixtures/agilent_hplc.cdf");
    let mut e = Engine::default();
    let first = open(&mut e, "agilent_hplc.cdf", real);
    let p = json!({ "runs": [{ "id": first["id"] }] });
    let made = files(&mut e, "aia", &p);
    assert_eq!(made[0].0, "agilent_hplc.cdf");
    let ours = e.call("process", p, &[]).unwrap()["runs"][0]["peaks"].clone();
    let again = open(&mut e, "again.cdf", &made[0].1);
    let (a, b) = (&first["signals"][0], &again["signals"][0]);
    assert_eq!((a["values"].as_array().unwrap().len(), &a["name"], &a["units"], &first["sample"]), (b["values"].as_array().unwrap().len(), &b["name"], &b["units"], &again["sample"]));
    let near = |x: &Value, y: &Value, by: f64| assert!((x.as_f64().unwrap() - y.as_f64().unwrap()).abs() <= by * x.as_f64().unwrap().abs().max(1e-6), "{x} {y}");
    near(&a["step_min"], &b["step_min"], 1e-6);
    for (x, y) in a["values"].as_array().unwrap().iter().zip(b["values"].as_array().unwrap()) {
        near(x, y, 1e-6);
    }
    let theirs = b["vendor"].as_array().unwrap();
    assert_eq!(theirs.len(), ours.as_array().unwrap().len());
    assert!(theirs.len() > 1);
    for (x, y) in ours.as_array().unwrap().iter().zip(theirs) {
        near(&x["area"], &y["area"], 1e-6);
        near(&x["retention_min"], &y["retention_min"], 1e-6);
        near(&x["height"], &y["height"], 1e-6);
    }
}

#[test]
fn a_run_without_peaks_still_makes_a_sound_file() {
    let mut e = Engine::default();
    let id = open(&mut e, "flat.csv", text(&[]).as_bytes())["id"].clone();
    let made = files(&mut e, "aia", &json!({ "runs": [{ "id": id }] }));
    let again = open(&mut e, "again.cdf", &made[0].1);
    assert_eq!(again["signals"][0]["values"].as_array().unwrap().len(), 2001);
    assert!(again["signals"][0].get("vendor").is_none());
}

#[test]
fn a_date_is_written_only_when_it_means_one_day() {
    let mut e = Engine::default();
    let mut stamp = |date: &str| {
        let body = format!("Acquired\t{date}\nTime (min)\tSignal (mAU)\n{}", text(&[(4.0, 100.0)]).split_once('\n').unwrap().1.replace(',', "\t"));
        let id = open(&mut e, "a.txt", body.as_bytes())["id"].clone();
        let out = e.call("export", json!({ "kind": "aia", "runs": [{ "id": id }] }), &[]).unwrap();
        let b = bytes(out["files"][0]["data"].as_str().unwrap());
        let at = b.windows(25).position(|w| w == b"injection_date_time_stamp");
        at.map(|a| String::from_utf8_lossy(&b[a + 36..a + 55]).into_owned())
    };
    for (date, want) in [("2020-01-03 17:30:05", Some("20200103173005+0000")), ("03-Jan-20, 17:30:05", Some("20200103173005+0000")), ("13/1/2020 5:30:05 PM", Some("20200113173005+0000")), ("1/13/2020 12:30:05 AM", Some("20200113003005+0000")), ("3/1/2020 17:30:05", None), ("soon", None), ("99/99/9999 99:99:99", None)] {
        assert_eq!(stamp(date).as_deref(), want, "{date}");
    }
}

#[test]
fn the_workbook_holds_formulas_and_their_results() {
    let mut e = Engine::default();
    let p = sequence(&mut e);
    let made = files(&mut e, "xlsx", &p);
    let parts = parts(&made[0].1);
    let part = |n: &str| &parts.iter().find(|p| p.0 == n).unwrap_or_else(|| panic!("{n}")).1;
    assert!(part("xl/workbook.xml").contains("fullCalcOnLoad=\"1\""));
    let cal = part("xl/worksheets/sheet3.xml");
    let value = |sheet: &str, formula: &str| -> f64 { sheet.split_once(&format!("<f>{formula}</f><v>")).unwrap_or_else(|| panic!("{formula} not in {sheet}")).1.split('<').next().unwrap().parse().unwrap() };
    // Worked with NumPy from the areas above.
    assert!((value(cal, "SLOPE(C3:C6,B3:B6)") - 9.95306122449).abs() < 1e-5);
    assert!((value(cal, "INTERCEPT(C3:C6,B3:B6)") - 0.36122448980).abs() < 1e-5);
    let res = part("xl/worksheets/sheet1.xml");
    for (row, want) in [(6, 1.41825), (7, 2.32371), (8, 27.78725)] {
        assert!((value(res, &format!("(H{row}-Calibration!$B$7)/Calibration!$B$8*I{row}")) - want).abs() < 2e-5);
    }
    // Every formula has a result, for programs that do not work it out themselves.
    for (name, body) in &parts {
        assert_eq!(body.matches("<f>").count(), body.matches("</f><v>").count(), "{name}");
    }
    // A name from a file is text, whatever it starts with.
    assert!(res.contains("t=\"inlineStr\"><is><t xml:space=\"preserve\">=ba_1</t>") && !res.contains("<f>=") && !res.contains("<f>ba_1"));
    assert!(res.contains("+1&amp;&lt;&quot;x&quot;&gt;"));
    assert_eq!(made, files(&mut e, "xlsx", &p), "the same project gives the same bytes");
}

fn related_sequence(e: &mut Engine, against: &str) -> (Value, Value) {
    let mut runs: Vec<Value> = [(10.0, 100.0), (20.0, 200.0), (30.0, 300.0)].iter().map(|(x, a)| {
        let id = open(e, &format!("s{x}.csv"), text(&[(3.0, *a)]).as_bytes())["id"].clone();
        json!({ "id": id, "role": "standard", "amount": x })
    }).collect();
    if against == "reference" {
        let id = open(e, "ref.csv", text(&[(3.0, 100.0)]).as_bytes())["id"].clone();
        runs.push(json!({ "id": id, "sample": "ref" }));
    }
    let id = open(e, "sample.csv", text(&[(3.0, 100.0), (5.0, 20.0)]).as_bytes())["id"].clone();
    runs.push(json!({ "id": id, "sample": "sample" }));
    let mut related = json!({ "main": "A", "against": against, "limit_percent": 1.0, "limit_total_percent": 2.0, "threshold_percent": 0.1 });
    if against == "reference" {
        related["reference"] = json!({ "sample": "ref", "percent": 0.1 });
    }
    let p = json!({
        "method": { "compounds": [{ "name": "A", "retention_min": 3.0, "window_min": 0.2 }], "calibration": { "weight": "none", "unit": "mg/L" }, "related": related },
        "runs": runs
    });
    let out = e.call("process", p.clone(), &[]).unwrap();
    (p, out)
}

fn sheet_cell(sheet: &str, r: &str) -> String {
    let start = sheet.find(&format!("<c r=\"{r}\"")).unwrap_or_else(|| panic!("cell {r} in {sheet}"));
    let rest = &sheet[start..];
    rest[..rest.find("</c>").unwrap()].to_string()
}

fn formula_and_value(cell: &str) -> (Option<String>, f64) {
    let f = cell.find("<f>").and_then(|a| cell[a + 3..].split_once("</f>")).map(|(f, _)| f.to_string());
    let v = cell.find("<v>").and_then(|a| cell[a + 3..].split_once("</v>")).map(|(v, _)| v.parse::<f64>().unwrap()).unwrap_or_else(|| panic!("no cached value in {cell}"));
    (f, v)
}

fn cell_value(sheet: &str, r: &str) -> f64 { formula_and_value(&sheet_cell(sheet, r)).1 }

fn eval_formula(sheet: &str, f: &str) -> f64 {
    f.split('+').map(|term| {
        let parts: Vec<&str> = term.split('/').collect();
        let vals: Vec<f64> = parts.iter().map(|c| cell_value(sheet, c)).collect();
        vals.iter().product::<f64>() / vals[1..].iter().product::<f64>()
    }).sum()
}

#[test]
fn related_substances_denominator_follows_its_area_cells() {
    let mut e = Engine::default();
    for against in ["main", "total", "reference"] {
        let (p, out) = related_sequence(&mut e, against);
        let rel = out["runs"].as_array().unwrap().iter().find(|r| r["related"].is_object()).unwrap_or_else(|| panic!("no related result for {against}: {out}"))["related"].clone();
        let entries = parts(&files(&mut e, "xlsx", &p)[0].1);
        let sheet = entries.iter().find(|p| p.1.contains("Compared with")).unwrap_or_else(|| panic!("no related sheet for {against}")).1.clone();
        let (formula, cached) = formula_and_value(&sheet_cell(&sheet, "B2"));
        let want = rel["compared_with"].as_f64().unwrap();
        assert!((cached - want).abs() <= 1e-9 * want.abs().max(1.0), "{against}: cached {cached} vs engine {want}");
        match against {
            "main" => {
                assert_eq!(formula.as_deref(), Some("D4"), "{against}");
                assert!((eval_formula(&sheet, formula.as_deref().unwrap()) - want).abs() < 1e-9 * want.abs(), "{against}");
                // Editing the main peak area moves the denominator with it: the main peak stays 100%.
                let (f4, _) = formula_and_value(&sheet_cell(&sheet, "F4"));
                let (f5, _) = formula_and_value(&sheet_cell(&sheet, "F5"));
                assert_eq!(f4.as_deref(), Some("$D$2*D4/E4/$B$2"));
                assert_eq!(f5.as_deref(), Some("$D$2*D5/E5/$B$2"));
                let (b_top, d4) = (cell_value(&sheet, "D4"), cell_value(&sheet, "D4"));
                let top = rel["stands_for_percent"].as_f64().unwrap();
                let main = top * (2.0 * d4) / 1.0 / (2.0 * b_top);
                let imp = top * cell_value(&sheet, "D5") / 1.0 / (2.0 * b_top);
                assert!((main - 100.0).abs() < 1e-6 && (imp - 0.5 * rel["peaks"][1]["percent"].as_f64().unwrap()).abs() < 1e-6, "{main} {imp}");
            }
            "total" => {
                assert_eq!(formula.as_deref(), Some("D4/E4+D5/E5"), "{against}");
                assert!((eval_formula(&sheet, formula.as_deref().unwrap()) - want).abs() < 1e-9 * want.abs(), "{against}");
            }
            "reference" => {
                assert!(formula.is_none(), "a reference solution keeps its number: {formula:?}");
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn the_plain_table_has_one_row_per_run_and_compound() {
    let mut e = Engine::default();
    let p = sequence(&mut e);
    let csv = String::from_utf8(files(&mut e, "csv", &p)[0].1.clone()).unwrap();
    let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(lines.len(), 8);
    assert!(lines[0].starts_with("run,file,sample,role,signal,sha256,acquired,compound,"));
    assert!(lines[5].starts_with("5,u.csv,'=ba_1,unknown,"), "{}", lines[5]);
    assert!(lines[6].contains("\"'+1&<\"\"x\"\">\""), "{}", lines[6]);
    assert!(lines[7].contains(",-3,"), "a number stays one: {}", lines[7]);
    assert!(lines.iter().all(|l| !l.split(',').any(|c| c.starts_with('='))));
}

#[test]
fn what_cannot_be_exported_is_refused() {
    let mut e = Engine::default();
    let p = sequence(&mut e);
    for (kind, runs) in [("pdf", p["runs"].clone()), ("aia", json!([])), ("aia", json!([{ "id": 99 }]))] {
        assert!(e.call("export", json!({ "kind": kind, "runs": runs }), &[]).is_err());
    }
    let mut one = p.clone();
    (one["kind"], one["run"]) = (json!("aia"), json!(2));
    assert_eq!(e.call("export", one, &[]).unwrap()["files"].as_array().unwrap().len(), 1);
    // Curves of every kind, repeats and all, hostile names included.
    let odd = "_x0041_\u{1}\u{FFFF}é".repeat(5000);
    for curve in ["linear", "linear_zero", "quadratic", "one_point"] {
        for mode in ["none", "overall", "each"] {
            let mut p = p.clone();
            (p["method"]["calibration"]["curve"], p["method"]["calibration"]["bracketing"], p["runs"][4]["sample"]) = (json!(curve), json!(mode), json!(odd));
            for (_, body) in parts(&files(&mut e, "xlsx", &p)[0].1) {
                assert!(!body.contains('\u{1}') && !body.contains('\u{FFFF}') && !body.contains("NaN") && !body.contains("inf<"));
            }
        }
    }
}

fn one_point_sequence(e: &mut Engine) -> Value {
    let mut runs: Vec<_> = [(0, 3.0), (2, 18.0), (2, 22.0)].iter().enumerate().map(|(i, &(x, area))| {
        let id = open(e, &format!("s{i}.csv"), text(&[(4.0, area)]).as_bytes())["id"].clone();
        json!({ "id": id, "role": "standard", "amount": x })
    }).collect();
    runs.push(json!({ "id": open(e, "sample.csv", text(&[(4.0, 30.0)]).as_bytes())["id"] }));
    json!({ "method": { "compounds": [{ "name": "A", "retention_min": 4.0, "window_min": 0.2 }],
        "calibration": { "curve": "one_point", "weight": "none" } }, "runs": runs })
}

#[test]
fn a_one_point_workbook_uses_only_positive_amounts() {
    let mut e = Engine::default();
    let mut p = one_point_sequence(&mut e);
    for weight in ["none", "1/x", "1/x2"] {
        p["method"]["calibration"]["weight"] = json!(weight);
        let out = e.call("process", p.clone(), &[]).unwrap();
        // (18/2 + 22/2)/2 = 10, so a response of 30 gives 3.
        assert!((out["curves"][0]["fit"]["coefficients"][1].as_f64().unwrap() - 10.0).abs() < 1e-5);
        assert!((out["runs"][3]["amounts"][0]["amount"].as_f64().unwrap() - 3.0).abs() < 1e-5);
        let entries = parts(&files(&mut e, "xlsx", &p)[0].1);
        let sheet = &entries.iter().find(|part| part.0 == "xl/worksheets/sheet3.xml").unwrap().1;
        assert!(sheet.contains("SUMPRODUCT(C3:C4/B3:B4)/COUNT(B3:B4)"), "weight {weight}");
        assert!(sheet.contains("no, the amount is 0"));
        assert_eq!(out["curves"][0]["points"][0]["zero"], true);
    }
}

#[test]
fn all_zero_one_point_curves_keep_their_verdict() {
    let mut e = Engine::default();
    let mut p = one_point_sequence(&mut e);
    for run in p["runs"].as_array_mut().unwrap().iter_mut().take(3) {
        run["amount"] = json!(0);
    }
    for weight in ["none", "1/x", "1/x2"] {
        p["method"]["calibration"]["weight"] = json!(weight);
        let out = e.call("process", p.clone(), &[]).unwrap();
        let curve = &out["curves"][0];
        assert!(curve["fit"].is_null());
        // Weighted zero rows were already excluded and did not add a failed check.
        let expected = (weight == "none").then_some(json!(false));
        assert_eq!(curve.get("pass"), expected.as_ref(), "weight {weight}");
        assert_eq!(out["failed"], u32::from(weight == "none"), "weight {weight}");
    }
}
