//! One run against a reference, peak by peak, for the terminal and for agents.
use crate::{brief::along, schema::*, session::{in_its_unit, Session}, together::csv, words::{digits, fit, table, wrap}};
use serde_json::{json, Value};

/// Opens the two and lets the engine compare them.
fn compared(s: &mut Session, o: &Value) -> Result<Value, String> {
    if o["project_file"].is_string() {
        if o["reference"].is_string() || o["run"].is_string() || !o["demo"].is_null() {
            return Err("give project_file and pair, or two files, not both".into());
        }
        let batch = crate::tools::comparison(s, o)?;
        let runs = batch["runs"].as_array().ok_or("project needs runs")?;
        let pick = |k: usize| -> Result<&Value, String> {
            let n = o["pair"][k].as_f64().ok_or("give pair as two run numbers, for example [1,2]")? as usize;
            runs.get(n.wrapping_sub(1)).ok_or_else(|| format!("choose two different runs from 1 to {}", runs.len()))
        };
        let (a, b) = (pick(0)?, pick(1)?);
        if a["id"] == b["id"] { return Err("choose two different project runs".into()) }
        let mut method = json!({});
        for k in ["integration", "compounds"] {
            if !batch["method"][k].is_null() { method[k] = batch["method"][k].clone() }
        }
        let mut v = s.engine.call("two", json!({"method":method, "runs":[a,b],
            "over_percent":o["over"], "line_up":o["line_up"], "same_size":o["same_size"]}), &[])?;
        v["reference"]["file"] = a["file"].clone();
        v["run"]["file"] = b["file"].clone();
        return Ok(v);
    }
    if !o["pair"].is_null() { return Err("pair needs project_file".into()) }
    let mut runs = vec![];
    let mut compounds = json!([]);
    if o["demo"].is_string() || o["demo"] == true {
        let d = s.engine.call("two_demo", json!({ "name": o["demo"].as_str() }), &[]).map_err(|e| {
            let names = s.engine.call("two_demos", json!({}), &[]).ok().and_then(|v| Some(v.as_array()?.iter().filter_map(|d| d["name"].as_str()).collect::<Vec<_>>().join("\", \""))).unwrap_or_default();
            format!("{e}. There are \"{names}\"")
        })?;
        for f in d["runs"].as_array().into_iter().flatten() {
            runs.push(s.engine.call("open", json!({ "name": f["name"] }), f["text"].as_str().unwrap_or("").as_bytes())?);
        }
        compounds = d["compounds"].clone();
    } else {
        // Two injections of one archive, or one from each of two.
        let which: Vec<Value> = match &o["injections"] {
            Value::Array(a) => a.clone(),
            Value::String(t) => t.split(',').map(|t| t.trim().parse::<u64>().map_or_else(|_| json!(t.trim()), |n| json!(n))).collect(),
            _ => vec![],
        };
        if !matches!(which.len(), 0 | 2) {
            return Err("injections takes two: the one of the reference, then the one of the run".into());
        }
        let (a, b) = (o["reference"].as_str().unwrap_or(""), o["run"].as_str().unwrap_or(""));
        if a.is_empty() || b.is_empty() { return Err("give reference and run as file paths, or project_file and pair".into()) }
        if a == b && (which.is_empty() || which[0] == which[1]) {
            return Err(format!("{a} is the reference and the run. Two runs are needed, or two injections of one file"));
        }
        for (k, f) in [a, b].into_iter().enumerate() {
            s.injection = which.get(k).cloned().unwrap_or(Value::Null);
            runs.push(s.raw(f)?);
        }
    }
    let mut v = s.engine.call("two", json!({
        "method": { "integration": { "from_min": o["from"], "to_min": o["to"] }, "compounds": compounds },
        "runs": runs.iter().map(|r| json!({ "id": r["id"], "signal": o["signal"] })).collect::<Vec<_>>(),
        "over_percent": o["over"].as_f64().unwrap_or(5.0), "line_up": o["line_up"] != false, "same_size": o["same_size"] != false,
    }), &[])?;
    for (k, r) in [("reference", &runs[0]), ("run", &runs[1])] {
        v[k]["file"] = r["file"].clone();
        v[k]["notes"] = r["notes"].clone();
    }
    Ok(v)
}

fn word(kind: &Value) -> &'static str {
    match kind.as_str().unwrap_or("") { "new" => "new", "gone" => "gone", "more" => "larger", "less" => "smaller", "uncertain" => "not sure", _ => "same" }
}

const HEADS: [&str; 12] = ["Peak", "At", "What", "Time in reference", "Time in run", "Area in reference", "Area in run", "Change in area (%)", "Change without the size of the run (%)", "Share in reference (%)", "Share in run (%)", "Why"];
fn rows(v: &Value) -> Vec<Vec<Value>> {
    let unit = along(v);
    let heads = HEADS.iter().map(|h| json!(if h.contains("Time") || *h == "At" { format!("{h} ({unit})") } else { h.to_string() })).collect();
    let round = |x: &Value, k: f64| x.as_f64().map_or(Value::Null, |x| json!((x * k).round() / k + 0.0));
    let mut out = vec![heads];
    for p in v["peaks"].as_array().into_iter().flatten() {
        let (a, b) = (&p["reference"], &p["run"]);
        out.push(vec![p["name"].clone(), round(&p["at_min"], 1e4), json!(word(&p["kind"])), round(&a["at_min"], 1e4), round(&b["at_min"], 1e4), round(&a["area"], 1e4), round(&b["area"], 1e4), round(&p["change_percent"], 1e2), round(&p["sized_percent"], 1e2), round(&a["share_percent"], 1e3), round(&b["share_percent"], 1e3), p["why"].clone()]);
    }
    out
}

/// `isocratic diff`: what to print.
pub fn command(files: &[String], o: &Value, json_out: bool) -> Result<String, String> {
    let mut o = o.clone();
    (o["reference"], o["run"]) = (json!(files.first()), json!(files.get(1).or(files.first())));
    (o["line_up"], o["same_size"]) = (json!(o["no_line_up"] != true), json!(o["keep_size"] != true));
    if let Some(pair) = o["runs"].as_str() {
        if files.len() != 1 { return Err("--runs needs one project and two run numbers, for example diff data.isocratic --runs 2,3".into()) }
        let pair = pair.split(',').map(|n| n.trim().parse::<usize>()).collect::<Result<Vec<_>, _>>().ok().filter(|v| v.len() == 2 && !v.contains(&0)).ok_or("--runs takes two numbers from 1, for example --runs 2,3")?;
        o["project_file"] = json!(files[0]);
        o["pair"] = json!(pair);
        o["allow_outside"] = json!(true);
        o["reference"] = Value::Null;
        o["run"] = Value::Null;
    }
    if files.is_empty() && !o["demo"].is_string() { o["demo"] = json!(true) }
    let mut s = Session { time_unit: o["time_unit"].clone(), ..Session::default() };
    let mut v = if o["summary"] == true { tool(&mut s, &o)? } else { compared(&mut s, &o)? };
    if json_out {
        in_its_unit(&mut v);
        return Ok(format!("{v}\n"));
    }
    if o["csv"] == true {
        return Ok(csv(&rows(&v)));
    }
    let unit = along(&v);
    let text = |x: &Value| x.as_str().unwrap_or("").to_string();
    let mut out = String::new();
    wrap("", &text(&v["verdict"]), &mut out);
    out.push('\n');
    for (k, title) in [("reference", "Reference  "), ("run", "Run        ")] {
        wrap(title, &format!("{}, {} peaks", text(&v[k]["name"]), v[k]["count"]), &mut out);
    }
    let sized = v["size_taken_out"] == true;
    let signed = |x: &Value| x.as_f64().map_or(String::new(), |x| if x.abs() < 0.05 { "0.0".into() } else if x.abs() < 10.0 { format!("{x:+.1}") } else { format!("{x:+.0}") });
    let share = |x: &Value| x.as_f64().map_or(String::new(), |x| format!("{x:.2}"));
    let list: Vec<Vec<String>> = v["peaks"].as_array().into_iter().flatten().map(|p| {
        let size = |k: &str| if p[k].is_null() { String::new() } else { digits(&p[k]["area"], 4) };
        vec![p["at_min"].as_f64().map_or(String::new(), |t| format!("{t:.2}")), fit(&text(&p["name"]), 18), word(&p["kind"]).into(), size("reference"), size("run"), signed(&p[if sized { "sized_percent" } else { "change_percent" }]), share(&p["reference"]["share_percent"]), share(&p["run"]["share_percent"])]
    }).collect();
    if !list.is_empty() {
        out.push('\n');
        table(&[&unit, "peak", "what", "ref", "run", if sized { "change % *" } else { "change %" }, "ref %", "run %"], 2, &list, &mut out);
    }
    if !list.is_empty() { wrap("  ", "ref and run are areas. ref % and run % are the share of all peak area.", &mut out) }
    if sized { wrap("  * ", &format!("After the size of the whole run is taken out: {}% of the reference", digits(&json!(100.0 * v["size"].as_f64().unwrap_or(1.0)), 3)), &mut out) }
    let unsure: Vec<&Value> = v["peaks"].as_array().into_iter().flatten().filter(|p| p["kind"] == "uncertain" || p["kind"] == "new" || p["kind"] == "gone").collect();
    if !unsure.is_empty() {
        out += "\nWhy\n";
        for p in unsure { wrap("  - ", &format!("{}: {}", p["name"].as_str().map_or_else(|| format!("{:.2} {unit}", p["at_min"].as_f64().unwrap_or(0.0)), String::from), text(&p["why"])), &mut out) }
    }
    let late = v["late_min"].as_f64().unwrap_or(0.0);
    let stretch = v["stretch_percent"].as_f64().unwrap_or(0.0);
    let moved = if v["lined_up"] != true { "The runs were not moved".to_string() } else if late.abs() < 0.005 && stretch.abs() < 0.05 { "The two came at the same time".into() } else {
        format!("The run came {:.2} {unit} {}{} and was laid on the reference", late.abs(), if late > 0.0 { "later" } else { "earlier" }, if stretch.abs() < 0.05 { String::new() } else { format!(", {:.1}% {},", stretch.abs(), if stretch > 0.0 { "slower" } else { "faster" }) })
    };
    out += "\nTo know\n";
    for f in v["facts"].as_array().into_iter().flatten() { wrap("  - ", &text(f), &mut out) }
    wrap("  - ", &format!("{moved}. Changes up to {}% are called the same{}.", digits(&v["over_percent"], 3), if v["differ"] == 0 { ". No difference does not prove that it is the same sample" } else { "" }), &mut out);
    let notes: Vec<String> = v["notes"].as_array().into_iter().flatten().map(&text).chain(["reference", "run"].iter().flat_map(|k| v[*k]["notes"].as_array().into_iter().flatten().map(|n| format!("{}: {}", text(&v[*k]["name"]), text(n))).collect::<Vec<_>>())).collect();
    if !notes.is_empty() {
        out += "\nBefore you trust this\n";
        for n in notes { wrap("  - ", &n, &mut out) }
    }
    Ok(out)
}

pub const ABOUT: &str = "One run against a reference, peak by peak: which peaks are new, gone, larger or smaller, and by how much, with the times lined up first. For stressed against fresh, batch against batch, seized sample against sample, before and after. For five or more runs of one method use compare_runs. uncertain means that noise or a larger peak could hide it. No difference does not prove that the samples are the same.";
/// What the agent tool `compare_two_runs` takes.
pub fn takes() -> Value {
    json!({
        "project_file": project_file(), "allow_outside": allow_outside(),
        "pair": { "type":"array", "minItems":2, "maxItems":2, "items":run(), "description":"With project_file, two run numbers from 1, reference first. Otherwise give reference and run as paths" },
        "reference": text("Path of the run to compare with"), "run": text("Path of the run to judge. The same path with two injections compares two runs of one archive"),
        "injections": { "type": "array", "minItems": 2, "maxItems": 2, "items": { "type": ["integer", "string"] }, "description": "For files that hold several runs: which one of the reference, which one of the run, by number from 1 or by name" },
        "signal": signal(), "time_unit": time_unit(), "from": number("Start, in the unit of the runs. Use it to skip the solvent front"), "to": number("End"),
        "over": number("Smallest change of an area to remark on, in percent. Default 5"),
        "line_up": { "type": "boolean", "description": "Default true. false compares at the times as recorded" },
        "same_size": { "type": "boolean", "description": "Default true: when nearly every peak changed by one factor, that is taken as the injection and divided out first. false leaves it in" },
    })
}
pub fn tool(s: &mut Session, a: &Value) -> Result<Value, String> {
    let v = compared(s, a)?;
    let round = |x: &Value, k: f64| x.as_f64().map_or(Value::Null, |x| json!((x * k).round() / k + 0.0));
    // Areas are signal times seconds, or signal times volume where the runs count in volume.
    let per = match along(&v) { "min" => "s", other => other };
    let side = |k: &str| json!({ "name": v[k]["name"], "file": v[k]["file"], "peaks": v[k]["count"], "area_unit": format!("{} x {per}", v[k]["units"].as_str().filter(|u| !u.is_empty()).unwrap_or("signal")), "notes": v[k]["notes"] });
    let table: Vec<Value> = v["peaks"].as_array().into_iter().flatten().map(|p| json!([p["name"], round(&p["at_min"], 1e3), word(&p["kind"]), round(&p["reference"]["area"], 1e3), round(&p["run"]["area"], 1e3), round(&p[if v["size_taken_out"] == true { "sized_percent" } else { "change_percent" }], 10.0), round(&p["reference"]["share_percent"], 1e3), round(&p["run"]["share_percent"], 1e3), p["why"]])).collect();
    Ok(json!({
        "verdict": v["verdict"], "differ": v["differ"], "uncertain": v["uncertain"], "facts": v["facts"], "notes": v["notes"], "reference": side("reference"), "run": side("run"), "measured_in": v["measured_in"],
        "lined_up": v["lined_up"], "late_min": round(&v["late_min"], 1e3), "stretch_percent": round(&v["stretch_percent"], 1e2), "size_percent": round(&json!(v["size"].as_f64().map(|s| 100.0 * s)), 10.0), "size_taken_out": v["size_taken_out"], "over_percent": v["over_percent"],
        "peaks": { "columns": ["name", "at_min", "what", "reference_area", "run_area", "change_percent", "reference_share_percent", "run_share_percent", "why"], "rows": table },
    }))
}
