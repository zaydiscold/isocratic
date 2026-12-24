//! Files for other programs: AIA/ANDI for chromatography software, a workbook with live formulas,
//! and one plain table.
use crate::{assay::exact, calibrate::{Curve, Weight}, engine::*, model::Run, related::Against, xlsx::{column, head, workbook, Cell, Sheet, Style}};
use serde_json::{json, Value};

/// Answers the operations of this part, or nothing when `op` is not one of them.
pub fn call(engine: &mut Engine, op: &str, params: &Value, _data: &[u8]) -> Option<Result<Value, String>> {
    (op == "export").then(|| export(engine, params))
}

/// `kind` is aia, xlsx or csv. The rest is what `process` takes, and `run` picks one run by its id.
/// Gives back files by name, with their bytes in base64, and what to know about them.
fn export(engine: &mut Engine, p: &Value) -> Result<Value, String> {
    let kind = p["kind"].as_str().unwrap_or("");
    if !["aia", "xlsx", "csv"].contains(&kind) {
        return Err(format!("there is no export called \"{kind}\". Use aia, xlsx or csv"));
    }
    let batch = json!({ "method": p.get("method").cloned().unwrap_or(json!({})), "runs": p["runs"], "saved": p["saved"].as_bool().unwrap_or(false) });
    let method: Method = serde_json::from_value(batch["method"].clone()).map_err(|e| e.to_string())?;
    let out = engine.call("process", batch, &[])?;
    let asked = p["runs"].as_array().map_or(&[][..], Vec::as_slice);
    let results = out["runs"].as_array().map_or(&[][..], Vec::as_slice);
    if results.is_empty() {
        return Err("there is no run to export".into());
    }
    let mut notes: Vec<String> = vec![];
    let file = |name: String, bytes: Vec<u8>| json!({ "name": name, "data": base64(&bytes) });
    let files: Vec<Value> = match kind {
        "aia" => {
            let mut files = vec![];
            for (r, a) in results.iter().zip(asked).filter(|(r, _)| p["run"].is_null() || r["id"] == p["run"]) {
                let run = engine.run(&r["id"])?;
                let signal = engine.which(run.id, &a["signal"])?;
                files.push(file(format!("{}.cdf", stem(&run.file)), aia(run, signal, r, &mut notes)?));
            }
            files
        }
        "csv" => vec![file("results.csv".into(), format!("\u{feff}{}", tidy(engine, &method, results, asked)?).into_bytes())],
        _ => vec![file("results.xlsx".into(), workbook(&sheets(engine, &method, &out, results, asked)?)?)],
    };
    if files.is_empty() {
        return Err("no such run".into());
    }
    notes.sort();
    notes.dedup();
    Ok(json!({ "files": files, "notes": notes }))
}

pub fn base64(b: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { LETTERS[(v >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// A file name without its folder and ending. "Standard 2.5 mg per L" has a point and no ending.
fn stem(name: &str) -> &str {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let ending = |e: &str| (1..=6).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphabetic());
    name.rsplit_once('.').map_or(name, |(a, e)| if ending(e) { a } else { name })
}

// ---- AIA/ANDI ----

/// The moment of injection as the format wants it. Nothing when the text could mean two dates.
fn moment(text: &str) -> Option<String> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    if digits.len() == 14 {
        let zone: String = text[14..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, '+' | '-')).collect();
        return Some(digits + if zone.len() == 5 { &zone } else { "+0000" });
    }
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let lower = text.to_lowercase();
    let parts: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let n = |i: usize| parts.get(i).and_then(|p| p.parse::<u32>().ok());
    let word = |i: usize| parts.get(i).and_then(|p| MONTHS.iter().position(|m| p.starts_with(m) && p.chars().all(char::is_alphabetic))).map(|m| m as u32 + 1);
    let whole = |y: u32| if y < 70 { 2000 + y } else if y < 100 { 1900 + y } else { y };
    let (y, m, d) = if parts.first().is_some_and(|p| p.len() == 4) {
        (n(0)?, n(1)?, n(2)?)
    } else if let Some(m) = word(1) {
        (whole(n(2)?), m, n(0)?)
    } else if let Some(m) = word(0) {
        (whole(n(2)?), m, n(1)?)
    } else {
        // 3/1/2020 is a day in January or in March. 13/1/2020 is not.
        let (a, b) = (n(0)?, n(1)?);
        let (m, d) = if a > 12 { (b, a) } else if b > 12 || a == b { (a, b) } else { return None };
        (whole(n(2)?), m, d)
    };
    let clock = parts.get(3).map(|p| p.trim_start_matches('t'));
    let (mut hour, minute, second) = (clock?.parse::<u32>().ok()?, n(4)?, n(5).unwrap_or(0));
    if parts.contains(&"pm") && hour < 12 {
        hour += 12;
    } else if parts.contains(&"am") && hour == 12 {
        hour = 0;
    }
    ((1900..2200).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) && hour < 24 && minute < 60 && second < 60).then(|| format!("{y:04}{m:02}{d:02}{hour:02}{minute:02}{second:02}+0000"))
}

fn floats(v: impl Iterator<Item = f64>) -> Vec<u8> {
    v.flat_map(|v| (v as f32).to_be_bytes()).collect()
}

fn padded(b: &[u8]) -> Vec<u8> {
    let mut v = b.to_vec();
    v.resize(b.len().next_multiple_of(4), 0);
    v
}

fn word(n: usize) -> [u8; 4] {
    (n as u32).to_be_bytes()
}

fn named(s: &str) -> Vec<u8> {
    [&word(s.len())[..], &padded(s.as_bytes())].concat()
}

fn attributes(list: &[(&str, String)]) -> Vec<u8> {
    if list.is_empty() {
        return vec![0; 8];
    }
    let mut b = [word(12), word(list.len())].concat();
    for (k, v) in list {
        b.extend(named(k));
        b.extend([word(2), word(v.len())].concat());
        b.extend(padded(v.as_bytes()));
    }
    b
}

/// Text cut to fit a fixed field, at a whole letter.
fn field(s: &str, len: usize) -> Vec<u8> {
    let mut end = s.len().min(len - 1);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut b = s.as_bytes()[..end].to_vec();
    b.resize(len, 0);
    b
}

/// The word on one compound of a sample. When only some of them failed, each gets its own.
fn state_of(verdict: &Value, compound: &Value) -> Value {
    if verdict["state"] != "partly usable" || compound.as_str().unwrap_or("").is_empty() {
        return verdict["state"].clone();
    }
    let lost = verdict["not_usable"].as_array().is_some_and(|l| l.contains(compound));
    if lost { json!("not usable") } else { verdict["others"].clone() }
}

/// One signal of a run with its peaks, as a classic netCDF file (ASTM E1947). Times are seconds and
/// numbers have four bytes, which is what other programs read.
fn aia(run: &Run, signal: usize, result: &Value, notes: &mut Vec<String>) -> Result<Vec<u8>, String> {
    let s = &run.signals[signal];
    if let Some(a) = s.axis.as_deref().filter(|a| *a != "min") {
        return Err(format!("{} is measured along {a}. An AIA file holds time only", run.file));
    }
    if s.values.iter().any(|v| !(*v as f32).is_finite()) {
        return Err(format!("{}: a value is too large for an AIA file", run.file));
    }
    let n = s.values.len();
    let peaks = result["peaks"].as_array().map_or(&[][..], Vec::as_slice);
    let text = |s: &str| s.chars().filter(|c| !c.is_control()).collect::<String>();
    let mut about = vec![
        ("dataset_completeness", if peaks.is_empty() { "C1" } else { "C1+C2" }.to_string()),
        ("aia_template_revision", "1.0".into()),
        ("netcdf_revision", "2.3.2".into()),
        ("languages", "English".into()),
        ("source_file_reference", text(&run.file)),
        ("sample_name", text(result["sample"].as_str().unwrap_or(&run.sample))),
        ("detector_name", text(&s.name)),
        ("detector_unit", text(&s.units)),
        ("retention_unit", "seconds".into()),
        ("peak_processing_results_comments", format!("Isocratic {}", crate::VERSION)),
    ];
    if !run.operator.is_empty() {
        about.push(("operator_name", text(&run.operator)));
    }
    if !run.method.is_empty() {
        about.push(("detection_method_name", text(&run.method)));
    }
    match moment(&run.acquired) {
        Some(t) => {
            if t.ends_with("+0000") && !run.acquired.contains("+0000") {
                notes.push("The files name no time zone, so the injection times are written as they are, with +0000".into());
            }
            about.push(("injection_date_time_stamp", t));
        }
        None => notes.push(if run.acquired.is_empty() { "The files do not say when they were injected, so the export does not either".into() } else { format!("{} was injected \"{}\". That can be read in more than one way, so the export leaves it out", run.file, run.acquired) }),
    }
    let (low, high) = s.values.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let at = |k: &str| floats(peaks.iter().map(|p| p[k].as_f64().unwrap_or(0.0) * 60.0));
    let get = |k: &str| floats(peaks.iter().map(|p| p[k].as_f64().unwrap_or(0.0)));
    let end = |i: usize| floats(peaks.iter().map(|p| p["baseline"][i].as_f64().unwrap_or(0.0)));
    let name = |k: usize| result["amounts"].as_array().into_iter().flatten().find(|a| a["peak"] == k).and_then(|a| a["compound"].as_str()).unwrap_or("");
    let code = |i: usize| -> Vec<u8> { peaks.iter().flat_map(|p| [p["kind"].as_str().filter(|k| k.len() == 2).map_or(0, |k| k.as_bytes()[i]), 0]).collect() };
    let mut dims = vec![("_2_byte_string", 2), ("_32_byte_string", 32), ("point_number", n)];
    // Name, dimensions, attributes, type (2 letters, 5 numbers of four bytes), bytes.
    let mut vars: Vec<(&str, Vec<usize>, Vec<(&str, String)>, usize, Vec<u8>)> = vec![
        ("detector_maximum_value", vec![], vec![], 5, floats([high].into_iter())),
        ("detector_minimum_value", vec![], vec![], 5, floats([low].into_iter())),
        ("actual_run_time_length", vec![], vec![], 5, floats([s.step_min * 60.0 * (n - 1) as f64].into_iter())),
        ("actual_sampling_interval", vec![], vec![], 5, floats([s.step_min * 60.0].into_iter())),
        ("actual_delay_time", vec![], vec![], 5, floats([s.start_min * 60.0].into_iter())),
        ("ordinate_values", vec![2], vec![("uniform_sampling_flag", "Y".into()), ("units", text(&s.units))], 5, floats(s.values.iter().copied())),
        // OpenChrom works out its own step from the length of the run and cuts it to whole milliseconds,
        // unless every time is listed.
        ("raw_data_retention", vec![2], vec![], 5, floats((0..n).map(|i| s.time(i) * 60.0))),
    ];
    // A dimension of zero would mean something else in this format.
    if !peaks.is_empty() {
        dims.push(("peak_number", peaks.len()));
        vars.extend([
            ("peak_retention_time", vec![3], vec![], 5, at("retention_min")),
            ("peak_name", vec![3, 1], vec![], 2, (0..peaks.len()).flat_map(|k| field(name(k), 32)).collect()),
            ("peak_start_time", vec![3], vec![], 5, at("start_min")),
            ("peak_end_time", vec![3], vec![], 5, at("end_min")),
            ("peak_width", vec![3], vec![], 5, at("width_half_min")),
            ("peak_area", vec![3], vec![], 5, get("area")),
            ("peak_area_percent", vec![3], vec![], 5, get("area_percent")),
            ("peak_height", vec![3], vec![], 5, get("height")),
            ("baseline_start_time", vec![3], vec![], 5, at("start_min")),
            ("baseline_start_value", vec![3], vec![], 5, end(0)),
            ("baseline_stop_time", vec![3], vec![], 5, at("end_min")),
            ("baseline_stop_value", vec![3], vec![], 5, end(1)),
            ("peak_start_detection_code", vec![3, 0], vec![], 2, code(0)),
            ("peak_stop_detection_code", vec![3, 0], vec![], 2, code(1)),
        ]);
        if peaks.iter().any(|p| !p["baseline_curve"].is_null()) {
            notes.push("Some peaks stand on a curved baseline. An AIA file only holds straight ones, so another program that measures again will find other areas for those".into());
        }
    }
    let header = |starts: &[usize]| -> Vec<u8> {
        let mut h = b"CDF\x01\0\0\0\0".to_vec();
        h.extend([word(10), word(dims.len())].concat());
        for (k, v) in &dims {
            h.extend(named(k));
            h.extend(word(*v));
        }
        h.extend(attributes(&about));
        h.extend([word(11), word(vars.len())].concat());
        for ((k, d, a, kind, b), from) in vars.iter().zip(starts) {
            h.extend(named(k));
            h.extend(word(d.len()));
            d.iter().for_each(|d| h.extend(word(*d)));
            h.extend(attributes(a));
            h.extend([word(*kind), word(b.len().next_multiple_of(4)), word(*from)].concat());
        }
        h
    };
    let mut at = header(&vec![0; vars.len()]).len();
    let starts: Vec<usize> = vars.iter().map(|v| { let from = at; at += v.4.len().next_multiple_of(4); from }).collect();
    if i32::try_from(at).is_err() {
        return Err(format!("{} is too long for an AIA file", run.file));
    }
    let mut out = header(&starts);
    vars.iter().for_each(|v| out.extend(padded(&v.4)));
    Ok(out)
}

// ---- One plain table ----

/// Keeps a spreadsheet from running text as a formula. Numbers stay as they are.
fn quoted(v: &Value) -> String {
    let s = match v {
        Value::Null => return String::new(),
        Value::Number(n) => return n.to_string(),
        Value::Bool(b) => return if *b { "yes" } else { "no" }.into(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; "),
        other => other.to_string(),
    };
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) && s.parse::<f64>().is_err() { format!("'{s}") } else { s };
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// Every unit the runs are measured in, once.
fn counted(engine: &Engine, results: &[Value], asked: &[Value]) -> Result<Vec<String>, String> {
    let mut all = vec![];
    for (r, a) in results.iter().zip(asked) {
        let run = engine.run(&r["id"])?;
        let u = run.signals[engine.which(run.id, &a["signal"])?].along().to_string();
        if !all.contains(&u) { all.push(u) }
    }
    Ok(all)
}

/// One row per run and compound, one column per fact. Without compounds, one row per peak.
fn tidy(engine: &Engine, m: &Method, results: &[Value], asked: &[Value]) -> Result<String, String> {
    let names = ["run", "file", "sample", "role", "signal", "sha256", "acquired", "compound", "retention_min", "area", "height", "signal_unit", "area_percent", "amount", "amount_unit", "error_percent", "content", "percent_of_label", "note", "warnings", "by_hand", "verdict", "reasons"];
    let own = counted(engine, results, asked)?.iter().any(|u| u != "min");
    let mut out = names.join(",");
    if own {
        // The unit then stands beside every number, as runs may differ.
        out = out.replace("retention_min", "retention") + ",measured_in";
    }
    out += "\r\n";
    for (i, (r, a)) in results.iter().zip(asked).enumerate() {
        let run = engine.run(&r["id"])?;
        let s = &run.signals[engine.which(run.id, &a["signal"])?];
        let mut add = |compound: &Value, p: &Value, a: &Value| {
            let has = !a["amount"].is_null();
            let mut row = vec![json!(i + 1), r["file"].clone(), r["sample"].clone(), r["role"].clone(), json!(s.name), r["sha256"].clone(), json!(run.acquired), compound.clone(), p["retention_min"].clone(), p["area"].clone(), p["height"].clone(), json!(s.units), p["area_percent"].clone(),
                a["amount"].clone(), if has { json!(m.calibration.unit) } else { Value::Null }, a["error_percent"].clone(), a["prepared"]["content"].clone(), a["prepared"]["percent_of_label"].clone(), a["note"].clone(), if a["flags"].is_array() { a["flags"].clone() } else { p["warnings"].clone() }, p["manual"].clone(), state_of(&r["verdict"], compound), r["verdict"]["reasons"].clone()];
            if own { row.push(json!(s.along())) }
            out += &(row.iter().map(quoted).collect::<Vec<_>>().join(",") + "\r\n");
        };
        if m.compounds.is_empty() {
            r["peaks"].as_array().into_iter().flatten().for_each(|p| add(&Value::Null, p, &Value::Null));
        }
        for a in r["amounts"].as_array().into_iter().flatten() {
            add(&a["compound"], a["peak"].as_u64().map_or(&Value::Null, |k| &r["peaks"][k as usize]), a);
        }
    }
    Ok(out)
}

// ---- Workbook ----

fn three(v: &Value) -> Cell {
    v.as_f64().map_or(Cell::Empty, |v| Cell::Number(v, Style::Three))
}
fn two(v: &Value) -> Cell {
    v.as_f64().map_or(Cell::Empty, |v| Cell::Number(v, Style::Two))
}
/// Every digit, for what the formulas count with.
fn full(v: &Value) -> Cell {
    v.as_f64().map_or(Cell::Empty, |v| Cell::Number(v, Style::Plain))
}
fn words(v: &Value) -> Cell {
    match v {
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(". ").into(),
        v => v.as_str().unwrap_or("").into(),
    }
}
fn title(s: impl Into<String>) -> Cell {
    Cell::Text(s.into(), Style::Title)
}

/// Where the three terms of one curve stand on the Calibration sheet, as absolute cells.
#[derive(Clone)]
struct Terms([String; 3]);

/// Writes one curve with its points and formulas under what is already on the sheet.
fn curve(rows: &mut Vec<Vec<Cell>>, m: &Method, heading: String, fit: &Value, problem: &Value, points: &[(&str, &Value)]) -> Option<Terms> {
    let used: Vec<&(&str, &Value)> = points.iter().filter(|p| p.1["skipped"] != true && p.1["zero"] != true).collect();
    let left: Vec<&(&str, &Value)> = points.iter().filter(|p| p.1["skipped"] == true || p.1["zero"] == true).collect();
    rows.push(vec![title(heading)]);
    if let Some(p) = problem.as_str() {
        rows.push(vec![p.into()]);
    }
    rows.push(head(&["File", "Amount", "Response", "Weight", "Back-calculated", "Error %", "On the curve"]));
    let first = rows.len() + 1;
    let last = first + used.len() - usize::from(!used.is_empty());
    let c: Vec<f64> = fit["coefficients"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    let there = c.len() == 3 && !used.is_empty();
    // The terms stand below the points, four lines of their own.
    let base = last + left.len() + 1;
    let terms = Terms([0, 1, 2].map(|i| format!("$B${}", base + i)));
    let weigh = m.calibration.weight;
    let weighted = weigh != Weight::None && m.calibration.curve != Curve::OnePoint;
    for (on, (file, p)) in used.iter().map(|p| (true, p)).chain(left.iter().map(|p| (false, p))) {
        let r = rows.len() + 1;
        let x = p["amount"].as_f64().unwrap_or(0.0);
        let back = p["back"].as_f64();
        let mut row: Vec<Cell> = vec![(*file).into(), full(&p["amount"]), full(&p["response"])];
        row.push(match weigh {
            _ if !on => Cell::Empty,
            Weight::X if weighted => Cell::Formula(format!("1/B{r}"), Some(1.0 / x), Style::Plain),
            Weight::X2 if weighted => Cell::Formula(format!("1/B{r}^2"), Some(1.0 / (x * x)), Style::Plain),
            _ => Cell::Number(1.0, Style::Plain),
        });
        row.push(if there && back.is_some() { Cell::Formula(amount_of(&format!("C{r}"), &terms, c[2], ""), back, Style::Three) } else { three(&p["back"]) });
        row.push(p["error_percent"].as_f64().map_or(Cell::Empty, |e| Cell::Formula(format!("100*(E{r}/B{r}-1)"), Some(e), Style::Two)));
        row.push(if on { "yes" } else if p["skipped"] == true { "no, left out by hand" } else { "no, the amount is 0" }.into());
        rows.push(row);
    }
    if !there {
        rows.push(vec![]);
        return None;
    }
    let (x, y, w) = (format!("B{first}:B{last}"), format!("C{first}:C{last}"), format!("D{first}:D{last}"));
    // Sums as Σ w·xⁱ·yʲ. Amounts are measured in parts of the largest, so the numbers stay close to 1.
    let top = format!("MAX({x})");
    let greatest = used.iter().filter_map(|p| p.1["amount"].as_f64()).fold(0.0, f64::max);
    let add = |i: i32, j: i32| -> f64 {
        used.iter().filter_map(|p| Some((p.1["amount"].as_f64()?, p.1["response"].as_f64()?))).map(|(x, y)| (x / greatest).powi(i) * y.powi(j) * match weigh { Weight::None => 1.0, Weight::X => 1.0 / x, Weight::X2 => 1.0 / (x * x) }).sum()
    };
    let sum = |i: i32, j: i32| format!("SUMPRODUCT({w}*({x}/{top})^{i}{})", if j == 1 { format!("*{y}") } else { String::new() });
    let [f0, f1, f2] = match m.calibration.curve {
        Curve::OnePoint => ["0".into(), format!("SUMPRODUCT({y}/{x})/COUNT({x})"), "0".into()],
        Curve::LinearZero => ["0".into(), format!("SUMPRODUCT({w}*{x}*{y})/SUMPRODUCT({w}*{x}*{x})"), "0".into()],
        Curve::Linear if !weighted => [format!("INTERCEPT({y},{x})"), format!("SLOPE({y},{x})"), "0".into()],
        Curve::Linear => {
            let slope = format!("(SUMPRODUCT({w})*SUMPRODUCT({w}*{x}*{y})-SUMPRODUCT({w}*{x})*SUMPRODUCT({w}*{y}))/(SUMPRODUCT({w})*SUMPRODUCT({w}*{x}*{x})-SUMPRODUCT({w}*{x})^2)");
            [format!("(SUMPRODUCT({w}*{y})-{}*SUMPRODUCT({w}*{x}))/SUMPRODUCT({w})", terms.0[1]), slope, "0".into()]
        }
        Curve::Quadratic => {
            // Cramer's rule on the three normal equations. The sums stand beside the terms.
            let s = |i: usize| format!("$E${}", base + i);
            let t = |i: usize| format!("$G${}", base + i);
            let det = |m: [[String; 3]; 3]| { let [a, b, c] = m; format!("({0}*({1}*{2}-{3}*{4})-{5}*({6}*{2}-{3}*{7})+{8}*({6}*{4}-{1}*{7}))", a[0], b[1], c[2], b[2], c[1], a[1], b[0], c[0], a[2]) };
            let with = |k: Option<usize>| [0, 1, 2].map(|r| [0, 1, 2].map(|c| if Some(c) == k { t(r) } else { s(r + c) }));
            let whole = det(with(None));
            [0, 1, 2].map(|k| format!("{}/{whole}{}", det(with(Some(k))), ["", &format!("/{top}"), &format!("/{top}^2")][k]))
        }
    };
    let model = format!("({}+{}*{x}+{}*{x}^2)", terms.0[0], terms.0[1], terms.0[2]);
    let r2 = format!("1-SUMPRODUCT({w}*({y}-{model})^2)/SUMPRODUCT({w}*({y}-SUMPRODUCT({w}*{y})/SUM({w}))^2)");
    let lines = [("Intercept", f0, Some(c[0])), ("Slope", f1, Some(c[1])), ("Bend", f2, Some(c[2])), ("r²", r2, fit["r2"].as_f64())];
    for (k, (name, f, v)) in (0..).zip(lines) {
        let mut row: Vec<Cell> = vec![name.into()];
        row.push(match v {
            None => "not for a single level".into(),
            Some(v) if f == "0" => Cell::Number(v, Style::Plain),
            Some(v) => Cell::Formula(f, Some(v), Style::Plain),
        });
        rows.push(row);
        if m.calibration.curve == Curve::Quadratic {
            let Some(row) = rows.last_mut() else { continue };
            row.extend([Cell::Empty, format!("sum {k}").into(), Cell::Formula(sum(k, 0), Some(add(k, 0)), Style::Plain)]);
            if k < 3 {
                row.extend([format!("sum {k} y").into(), Cell::Formula(sum(k, 1), Some(add(k, 1)), Style::Plain)]);
            }
        }
    }
    if m.calibration.curve == Curve::Quadratic {
        // The fourth power needs a line of its own, right below the third.
        rows.push(vec![Cell::Empty, Cell::Empty, Cell::Empty, "sum 4".into(), Cell::Formula(sum(4, 0), Some(add(4, 0)), Style::Plain)]);
    }
    rows.push(vec![]);
    Some(terms)
}

/// The formula that turns a response into an amount. `sheet` is put before every term.
fn amount_of(y: &str, t: &Terms, bend: f64, sheet: &str) -> String {
    let [a, b, c] = t.0.clone().map(|c| format!("{sheet}{c}"));
    if bend == 0.0 {
        format!("({y}-{a})/{b}")
    } else {
        // The same root as the program takes. On a falling start the other form of it.
        format!("IF({b}>0,2*({y}-{a})/({b}+SQRT({b}^2-4*{c}*({a}-{y}))),(SQRT({b}^2-4*{c}*({a}-{y}))-{b})/(2*{c}))")
    }
}

fn sheets(engine: &Engine, m: &Method, out: &Value, results: &[Value], asked: &[Value]) -> Result<Vec<Sheet>, String> {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let place = |id: &Value| results.iter().position(|r| r["id"] == *id).unwrap_or(0);
    let of = |id: &Value| results[place(id)]["file"].as_str().unwrap_or("");
    let unit = if m.calibration.unit.is_empty() { String::new() } else { format!(" ({})", m.calibration.unit) };
    let internal = m.calibration.internal.as_deref();

    // ---- Calibration, first in the making because Results points at it ----
    let mut cal: Vec<Vec<Cell>> = vec![];
    let mut terms: Vec<Vec<(Value, Option<Terms>)>> = vec![];
    for q in list(&out["curves"]) {
        let points = list(&q["points"]);
        let mut mine = vec![];
        if !points.is_empty() {
            let name = q["compound"].as_str().unwrap_or("");
            let all: Vec<(&str, &Value)> = points.iter().map(|p| (of(&p["run"]), p)).collect();
            match q["brackets"].as_array() {
                None => mine.push((Value::Null, curve(&mut cal, m, name.into(), &q["fit"], &q["problem"], &all))),
                Some(brackets) => for (k, b) in brackets.iter().enumerate() {
                    let ids: Vec<Value> = [&b["before"], &b["after"]].iter().flat_map(|s| list(s)).collect();
                    let some: Vec<Value> = points.iter().filter(|p| ids.contains(&p["run"])).map(|p| {
                        // What each standard comes to on this very curve.
                        let mut p = p.clone();
                        let fit: Option<crate::calibrate::Fit> = serde_json::from_value(b["fit"].clone()).ok();
                        let back = fit.zip(p["response"].as_f64()).and_then(|(f, y)| f.amount(y));
                        p["error_percent"] = json!(back.zip(p["amount"].as_f64()).filter(|(_, x)| *x > 0.0).map(|(b, x)| (b / x - 1.0) * 100.0));
                        p["back"] = json!(back);
                        p
                    }).collect();
                    let some: Vec<(&str, &Value)> = some.iter().map(|p| (of(&p["run"]), p)).collect();
                    let t = curve(&mut cal, m, format!("{name}, bracket {}", k + 1), &b["fit"], &b["problem"], &some);
                    mine.push((json!([b["before"], b["after"]]), t));
                },
            }
        }
        terms.push(mine);
    }

    // ---- Results: one line per run and compound ----
    let units = counted(engine, results, asked)?;
    // Runs that differ are told apart on the last sheet, where their problem names both units.
    let along = if units.len() == 1 { format!(" ({})", units[0]) } else { " (in the unit of the run)".into() };
    let when = format!("Retention{along}");
    let mut names = vec!["Run", "File", "Sample", "Role", "Compound", &when];
    let measure = if m.calibration.height { "Height" } else { "Area" };
    names.push(measure);
    if internal.is_some() {
        names.extend(["Internal standard", "Its amount"]);
    }
    let dilution = names.len() + 1;
    let amount_head = format!("Amount{unit}");
    names.extend(["Response", "Dilution", &amount_head, "Content", "Label claim", "% of label", "Note", "Warnings", "Verdict"]);
    let mut res = vec![head(&names)];
    // Where the response and the amount of each run and compound stand, for the repeats.
    let mut cells: Vec<Vec<usize>> = vec![];
    for (n, (r, a)) in results.iter().zip(asked).enumerate() {
        let mut mine = vec![];
        for (c, v) in list(&r["amounts"]).iter().enumerate() {
            let line = res.len() + 1;
            mine.push(line);
            let p = v["peak"].as_u64().map(|k| &r["peaks"][k as usize]);
            let size = |p: &Value| p[if m.calibration.height { "height" } else { "area" }].as_f64();
            let y = p.and_then(size);
            let mut row: Vec<Cell> = vec![Cell::Number((n + 1) as f64, Style::Plain), words(&r["file"]), words(&r["sample"]), words(&r["role"]), words(&v["compound"]), p.map_or(Cell::Empty, |p| three(&p["retention_min"])), Cell::from(None)];
            row[6] = y.map_or(Cell::Empty, |y| Cell::Number(y, Style::Plain));
            let mut response = y.map(|y| ("G".to_string() + &line.to_string(), y));
            if let Some(i) = internal {
                let own = v["compound"] == i;
                let beside = list(&r["amounts"]).iter().find(|a| a["compound"] == i).and_then(|a| size(&r["peaks"][a["peak"].as_u64()? as usize]));
                // Stated for this run, or one everywhere when no run states it.
                let stated = asked.iter().any(|a| a["amounts"][i].as_f64().is_some_and(|v| v > 0.0));
                let put = if stated { a["amounts"][i].as_f64().filter(|v| *v > 0.0) } else { Some(1.0) };
                row.push(beside.filter(|_| !own).map_or(Cell::Empty, |v| Cell::Number(v, Style::Plain)));
                row.push(put.filter(|_| !own).map_or(Cell::Empty, |v| Cell::Number(v, Style::Plain)));
                if !own {
                    response = y.zip(beside.filter(|b| *b > 0.0)).zip(put).map(|((y, b), a)| (format!("G{line}/H{line}*I{line}"), y / b * a));
                }
            }
            let yes = response.is_some();
            row.push(response.map_or(Cell::Empty, |(f, v)| Cell::Formula(f, Some(v), Style::Plain)));
            let (at_y, at_d, at_a) = (format!("{}{line}", column(dilution - 1)), format!("{}{line}", column(dilution)), format!("{}{line}", column(dilution + 1)));
            let standard = r["role"] == "standard";
            row.push(if standard { Cell::Empty } else { Cell::Number(a["dilution"].as_f64().or(r["dilution"].as_f64()).unwrap_or(1.0), Style::Plain) });
            let bracket = if v["bracket"].is_null() || terms[c].len() == 1 && terms[c][0].0.is_null() { Value::Null } else { json!([v["bracket"]["before"], v["bracket"]["after"]]) };
            let t = terms[c].iter().find(|t| t.0 == bracket).and_then(|t| t.1.clone());
            let bend = if m.calibration.curve == Curve::Quadratic { 1.0 } else { 0.0 };
            row.push(match (v["amount"].as_f64(), t) {
                (Some(x), Some(t)) if yes => Cell::Formula(format!("{}{}", amount_of(&at_y, &t, bend, "Calibration!"), if standard { String::new() } else { format!("*{at_d}") }), Some(x), Style::Three),
                (x, _) => x.into(),
            });
            let done = &v["prepared"];
            let claim = format!("{}{line}", column(dilution + 3));
            let content = format!("{}{line}", column(dilution + 2));
            let prep: Option<crate::assay::Prep> = serde_json::from_value(a["prep"].clone()).ok();
            row.push(done["content"].as_f64().zip(prep).map_or(Cell::Empty, |(v, p)| Cell::Formula(format!("{at_a}*{}", p.factor()), Some(v), Style::Three)));
            row.push(full(&done["label_claim"]));
            row.push(done["percent_of_label"].as_f64().map_or(Cell::Empty, |v| Cell::Formula(format!("100*{content}/{claim}"), Some(v), Style::Three)));
            row.extend([words(&v["note"]), words(&v["flags"]), words(&state_of(&r["verdict"], &v["compound"]))]);
            res.push(row);
        }
        cells.push(mine);
    }

    // ---- Every peak ----
    let mut peaks = vec![head(&["Run", "File", "Sample", "Peak", "Compound", &when, &format!("Start{along}"), &format!("End{along}"), "Area", "Area %", "Height", &format!("Width at half height{along}"), "Plates", "Tailing", "Resolution", "Signal to noise", "Signal unit", "Baseline", "By hand", "Warnings"])];
    for (n, (r, a)) in results.iter().zip(asked).enumerate() {
        let run = engine.run(&r["id"])?;
        let units = &run.signals[engine.which(run.id, &a["signal"])?].units;
        let own = list(&r["peaks"]);
        let (first, last) = (peaks.len() + 1, peaks.len() + own.len());
        for (k, p) in own.iter().enumerate() {
            let line = peaks.len() + 1;
            let who = list(&r["amounts"]).iter().find(|a| a["peak"] == k).map_or(Cell::Empty, |a| words(&a["compound"]));
            peaks.push(vec![
                Cell::Number((n + 1) as f64, Style::Plain), words(&r["file"]), words(&r["sample"]), Cell::Number((k + 1) as f64, Style::Plain), who, three(&p["retention_min"]), three(&p["start_min"]), three(&p["end_min"]), full(&p["area"]),
                Cell::Formula(format!("IF(I{line}>0,100*I{line}/SUMIF(I${first}:I${last},\">0\"),0)"), p["area_percent"].as_f64(), Style::Three),
                three(&p["height"]), three(&p["width_half_min"]), p["plates"].as_f64().map_or(Cell::Empty, |v| Cell::Number(v.round(), Style::Plain)), three(&p["tailing"]), three(&p["resolution"]), two(&p["signal_to_noise"]),
                units.as_str().into(), words(&p["kind"]), if p["manual"] == true { "yes" } else { "" }.into(), words(&p["warnings"]),
            ]);
        }
    }

    let mut all = vec![Sheet { name: "Results", frozen: 1, rows: res }, Sheet { name: "Peaks", frozen: 1, rows: peaks }];
    if !cal.is_empty() {
        all.push(Sheet { name: "Calibration", frozen: 0, rows: cal });
    }

    // ---- Repeats ----
    let repeats = list(&out["repeats"]);
    if !repeats.is_empty() {
        let mut rows = vec![head(&["Compound", "Runs", "Of", "Counted", "Mean", "RSD %", "Note"])];
        for q in &repeats {
            let c = m.compounds.iter().position(|c| q["compound"] == c.name).unwrap_or(0);
            let amount = q["of"] == "amount";
            let at = column(if amount { dilution + 1 } else { dilution - 1 });
            let runs = list(&q["runs"]);
            // Cells that are empty do not count, here as in the program.
            let refs: Vec<String> = runs.iter().filter_map(|id| Some(format!("Results!{at}{}", cells.get(place(id))?.get(c)?))).collect();
            let live = refs.len() <= 200;
            let refs = refs.join(",");
            let line = rows.len() + 1;
            let make = |f: String, v: &Value, k: Style| v.as_f64().map_or(Cell::Empty, |n| if live { Cell::Formula(f, Some(n), k) } else { Cell::Number(n, k) });
            rows.push(vec![
                words(&q["compound"]), runs.iter().map(|id| (place(id) + 1).to_string()).collect::<Vec<_>>().join(", ").into(), words(&q["of"]), full(&q["count"]),
                make(format!("AVERAGE({refs})"), &q["mean"], Style::Three), make(format!("100*STDEV({refs})/E{line}"), &q["rsd_percent"], Style::Two), words(&q["notes"]),
            ]);
        }
        all.push(Sheet { name: "Repeats", frozen: 1, rows });
    }

    // ---- Related substances ----
    if let Some(q) = &m.related {
        let mut rows = vec![];
        for (n, r) in results.iter().enumerate().filter(|(_, r)| r["related"].is_object()) {
            let t = &r["related"];
            rows.push(vec![title(format!("Run {}, {}", n + 1, r["sample"].as_str().unwrap_or("")))]);
            if let Some(p) = t["problem"].as_str() {
                rows.extend([vec![p.into()], vec![]]);
                continue;
            }
            rows.push(vec!["Compared with".into(), full(&t["compared_with"]), "which stands for %".into(), full(&t["stands_for_percent"])]);
            let top = rows.len();
            rows.push(head(&["Compound", &when, "Relative retention", measure, "Relative response", "%", "Rounded", "Reported", "Limit", "Note"]));
            let first = rows.len() + 1;
            let mut counted: Vec<String> = vec![];
            let mut main_line = None;
            for p in list(&t["peaks"]) {
                let line = rows.len() + 1;
                if p["ignored"].is_null() { counted.push(format!("D{line}/E{line}")); }
                if p["main"] == true { main_line = Some(line); }
                rows.push(vec![
                    words(&p["compound"]), three(&p["retention_min"]), three(&p["relative_retention"]), full(&p["area"]), full(&p["relative_response"]),
                    p["percent"].as_f64().map_or(Cell::Empty, |v| Cell::Formula(format!("$D${top}*D{line}/E{line}/$B${top}"), Some(v), Style::Three)),
                    if p["reported"] == true { full(&p["rounded"]) } else { Cell::Empty }, if p["main"] == true { "main peak" } else if p["reported"] == true { "yes" } else { "no" }.into(), full(&p["limit"]), words(&p["ignored"]),
                ]);
            }
            // With the same run in view the denominator is the live area of what counts, so editing a
            // peak in the sheet moves every percentage together. A reference solution keeps its number.
            if let Some(v) = t["compared_with"].as_f64() {
                let cell = match q.against {
                    Against::Reference => None,
                    Against::Main => main_line.map(|line| Cell::Formula(format!("D{line}"), Some(v), Style::Plain)),
                    Against::Total if !counted.is_empty() => Some(Cell::Formula(counted.join("+"), Some(v), Style::Plain)),
                    Against::Total => None,
                };
                if let Some(cell) = cell {
                    rows[top - 1][1] = cell;
                }
            }
            let last = rows.len();
            rows.push(vec!["Total, of what is reported".into(), Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty, t["total"].as_f64().map_or(Cell::Empty, |v| Cell::Formula(format!("SUMIF(H{first}:H{last},\"yes\",F{first}:F{last})"), Some(v), Style::Three)), full(&t["total_rounded"]), Cell::Empty, full(&t["total_limit"])]);
            rows.push(vec![format!("Reported above {}%, compared {}", exact(q.threshold_percent), if q.round_first { "after rounding" } else { "before rounding" }).into()]);
            rows.push(vec!["Rounded, reported and ignored were decided when this was saved. They do not follow a number changed here".into()]);
            rows.extend(list(&t["notes"]).iter().map(|t| vec![words(t)]));
            rows.push(vec![]);
        }
        if !rows.is_empty() {
            all.push(Sheet { name: "Related substances", frozen: 0, rows });
        }
    }

    // ---- Content uniformity ----
    let u = &out["uniformity"];
    if u.is_object() {
        let mut rows = vec![vec![title(format!("Content uniformity, {}", u["compound"].as_str().unwrap_or("")))]];
        if let Some(p) = u["problem"].as_str() {
            rows.push(vec![p.into()]);
        } else {
            rows.push(head(&["Run", "% of label"]));
            let c = m.compounds.iter().position(|c| u["compound"] == c.name).unwrap_or(0);
            let at = column(dilution + 4);
            let units = list(&u["runs"]);
            for r in &units {
                rows.push(vec![of(&r["run"]).into(), Cell::Formula(format!("Results!{at}{}", cells[place(&r["run"])][c]), r["percent_of_label"].as_f64(), Style::Three)]);
            }
            let range = format!("B3:B{}", rows.len());
            let base = rows.len() + 1;
            let target = m.uniformity.as_ref().map_or(100.0, |u| u.target_percent);
            for (name, f, k) in [("Mean", format!("AVERAGE({range})"), "mean"), ("Standard deviation", format!("STDEV({range})"), "deviation"), ("Reference value", format!("MIN(MAX(B{base},98.5),{})", exact(target.max(101.5))), "reference"), ("Acceptance value", format!("ABS(B{}-B{base})+{}*B{}", base + 2, if units.len() == 30 { "2" } else { "2.4" }, base + 1), "acceptance_value")] {
                rows.push(vec![name.into(), Cell::Formula(f, u[k].as_f64(), Style::Two)]);
            }
            rows.push(vec!["Limit".into(), full(&u["limit"])]);
            rows.push(vec!["Units outside 75 to 125% of the reference".into(), full(&u["outside"])]);
            rows.push(vec!["Outcome".into(), words(&u["verdict"])]);
        }
        all.push(Sheet { name: "Content uniformity", frozen: 0, rows });
    }

    // ---- Where it all comes from ----
    let mut about: Vec<Vec<Cell>> = vec![vec![title("About these numbers")], vec![format!("Made by Isocratic {}. The program's own results are stored beside every formula.", crate::VERSION).into()]];
    about.push(vec![format!("Tests passed {}, failed {}, not tested {}.", out["passed"], out["failed"], out["not_tested"]).into()]);
    about.push(vec![]);
    about.push(head(&["Run", "File", "Fingerprint (SHA-256)", "Notes, problems and reasons"]));
    for (n, r) in results.iter().enumerate() {
        let run = engine.run(&r["id"])?;
        let said = run.notes.iter().map(|n| json!(n)).chain(list(&r["notes"])).chain(list(&r["verdict"]["reasons"])).chain(list(&out["problems"]).into_iter().filter(|p| p["run"] == r["id"]).map(|p| p["problem"].clone()));
        about.push(vec![Cell::Number((n + 1) as f64, Style::Plain), words(&r["file"]), words(&r["sha256"]), words(&said.collect())]);
    }
    about.push(vec![]);
    about.push(head(&["Compound", "What to know about its curve"]));
    for q in list(&out["curves"]) {
        let said: Vec<Value> = list(&q["notes"]).into_iter().chain(q["detection_note"].as_str().map(|p| json!(p))).chain(q["problem"].as_str().map(|p| json!(p))).collect();
        about.push(vec![words(&q["compound"]), words(&json!(said))]);
    }
    about.push(vec![]);
    about.push(head(&["Method"]));
    let method = serde_json::to_string_pretty(m).map_err(|e| e.to_string())?;
    about.extend(method.lines().map(|l| vec![l.into()]));
    all.push(Sheet { name: "About", frozen: 0, rows: about });
    Ok(all)
}
