//! Results as a table for a spreadsheet or a script: one row per result, one thing per column.
use crate::{brief::along, session::{tidy, write_new}};
use serde_json::{json, Value};

pub const ENDINGS: [&str; 2] = ["csv", "tsv"];
pub const KINDS: [&str; 4] = ["amounts", "peaks", "checks", "calibration"];

/// A cell as the app writes it. A number stays a number. Text that a spreadsheet would run as a
/// formula gets a quote in front.
pub fn cell(v: &Value, tabs: bool) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
        Value::Number(n) => return plain(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let number = s.trim().parse::<f64>().is_ok_and(f64::is_finite);
    let s = if !number && s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s };
    if tabs {
        tidy(&s)
    } else if s.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// A number with every digit it has, in the form that both spreadsheets and scripts read.
fn plain(f: f64) -> String {
    let size = f.abs();
    if !f.is_finite() { return String::new() }
    if f == 0.0 { return "0".into() }
    if (1e-6..1e21).contains(&size) { return format!("{f}") }
    let s = format!("{f:e}");
    if s.contains("e-") { s } else { s.replace('e', "e+") }
}

fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> + 'a {
    v[k].as_array().into_iter().flatten()
}
fn said(v: &Value, k: &str) -> String {
    list(v, k).filter_map(Value::as_str).collect::<Vec<_>>().join(". ")
}
const ROLES: [(&str, &str); 4] = [("standard", "Standard"), ("check", "Check"), ("blank", "Blank"), ("unknown", "Sample")];
fn role(r: &Value) -> &'static str {
    ROLES.iter().find(|x| r["role"] == x.0).map_or("Sample", |x| x.1)
}

/// The heading and the rows of one table.
pub fn rows(p: &Value, v: &Value, what: &str) -> Vec<Vec<Value>> {
    let unit = p["method"]["calibration"]["unit"].as_str().unwrap_or("");
    let heads = |h: &[&str]| -> Vec<Value> { h.iter().map(|x| json!(x)).collect() };
    let stated = |n: usize, name: &Value| { let r = &p["runs"][n]; let own = &r["amounts"][name.as_str().unwrap_or("")]; if own.is_null() { r["amount"].clone() } else { own.clone() } };
    let mut out = vec![];
    // Runs counted in anything but minutes say so in columns of their own, as in the app.
    let own = list(v, "runs").any(|r| r["measured_in"].is_string());
    let mut units: Vec<&str> = list(v, "runs").map(along).collect();
    units.sort_unstable();
    units.dedup();
    let headed = |mut h: Vec<Value>| -> Vec<Value> {
        for t in h.iter_mut().filter(|_| own) {
            if let Some(bare) = t.as_str().and_then(|t| t.strip_suffix(" (min)")) { *t = json!(if units.len() > 1 { bare.to_string() } else { format!("{bare} ({})", units[0]) }) }
        }
        if own { h.extend([json!("Counted in"), json!("Unit of area")]) }
        h
    };
    let ends = |r: &Value| -> Vec<Value> { if own { vec![json!(along(r)), if r["area_unit"].is_null() { json!(format!("{} x s", r["units"].as_str().unwrap_or("signal"))) } else { r["area_unit"].clone() }] } else { vec![] } };
    // What speaks against a sample goes with every number taken from it.
    let judged = list(v, "runs").any(|r| r["verdict"].is_object());
    let verdict = |r: &Value| -> Vec<Value> {
        let (v, lost) = (&r["verdict"], list(&r["verdict"], "not_usable").filter_map(Value::as_str).collect::<Vec<_>>());
        if !judged { return vec![] }
        vec![if lost.is_empty() { v["state"].clone() } else { json!(format!("{}: not {}", v["state"].as_str().unwrap_or(""), lost.join(" and not "))) }, json!(said(v, "reasons"))]
    };
    let one = |of: &dyn Fn(&Value) -> String| -> String {
        let mut all: Vec<String> = list(v, "runs").map(of).collect();
        all.sort_unstable();
        all.dedup();
        if all.len() == 1 && !all[0].is_empty() { format!(" ({})", all[0]) } else { String::new() }
    };
    let area = format!("Area{}", one(&|r| r["area_unit"].as_str().map_or_else(|| r["units"].as_str().map_or(String::new(), |u| format!("{u} x s")), String::from)));
    let height = format!("Height{}", one(&|r| r["units"].as_str().unwrap_or("").into()));
    let judging = |mut h: Vec<Value>| -> Vec<Value> {
        if let Some(at) = h.iter().position(|t| t == "Set by hand").filter(|_| judged) { h.splice(at + 1..at + 1, [json!("Verdict"), json!("Why")]); }
        h
    };
    match what {
        "amounts" => {
            out.push(judging(headed(heads(&["Run", "Sample", "File", "Signal", "Type", "Compound", "Amount", "Unit", "Stated amount", "Error %", "Dilution", "Note", "Warnings", "Set by hand", "Peak", "Retention (min)", &area, &height]))));
            for (n, r) in list(v, "runs").enumerate() {
                for a in list(r, "amounts") {
                    let peak = a["peak"].as_u64().map_or(&Value::Null, |k| &r["peaks"][k as usize]);
                    out.push(vec![json!(n + 1), r["sample"].clone(), r["file"].clone(), r["signal"].clone(), json!(role(r)), a["compound"].clone(), a["amount"].clone(), json!(unit), stated(n, &a["compound"]), a["error_percent"].clone(), p["runs"][n]["dilution"].clone(), a["note"].clone(), json!(said(a, "flags")), json!(a["manual"] == true),
                        a["peak"].as_u64().map_or(Value::Null, |k| json!(k + 1)), peak["retention_min"].clone(), peak["area"].clone(), peak["height"].clone()]);
                    out.last_mut().into_iter().for_each(|row| { row.splice(14..14, verdict(r)); });
                    out.last_mut().into_iter().for_each(|row| row.extend(ends(r)));
                }
            }
        }
        "peaks" => {
            // The same rows as Every peak as CSV in the app.
            let amount = if unit.is_empty() { "Amount".into() } else { format!("Amount ({unit})") };
            out.push(judging(headed(heads(&["Run", "Sample", "File", "Signal", "Type", "Compound", "Retention (min)", &area, &height, "Area %", &amount, "Stated amount", "Dilution", "Note", "Warnings", "Set by hand", "Start (min)", "End (min)", "Width at half height (min)", "Tailing", "Plates", "Resolution", "S/N", "Baseline", "SHA-256"]))));
            for (n, r) in list(v, "runs").enumerate() {
                for (k, q) in list(r, "peaks").enumerate() {
                    let a = list(r, "amounts").find(|a| a["peak"] == k).unwrap_or(&Value::Null);
                    let g = |f: &str| q[f].clone();
                    out.push(vec![json!(n + 1), r["sample"].clone(), r["file"].clone(), r["signal"].clone(), json!(role(r)), a["compound"].clone(), g("retention_min"), g("area"), g("height"), g("area_percent"), a["amount"].clone(), if a.is_null() { Value::Null } else { stated(n, &a["compound"]) }, p["runs"][n]["dilution"].clone(), a["note"].clone(),
                        json!(if a.is_null() { said(q, "warnings") } else { said(a, "flags") }), json!(q["manual"] == true), g("start_min"), g("end_min"), g("width_half_min"), g("tailing"), g("plates"), g("resolution"), g("signal_to_noise"), g("kind"), r["sha256"].clone()]);
                    out.last_mut().into_iter().for_each(|row| { row.splice(16..16, verdict(r)); });
                    out.last_mut().into_iter().for_each(|row| row.extend(ends(r)));
                }
            }
        }
        "checks" => {
            out.push(heads(&["Run", "Sample", "File", "Compound", "Check", "Value", "Limit", "Limit is", "Result"]));
            for r in list(v, "runs") {
                for c in list(r, "checks") {
                    out.push(vec![r["run"].clone(), r["sample"].clone(), r["file"].clone(), c["compound"].clone(), c["check"].clone(), if c["value"].is_null() { json!("could not be measured") } else { c["value"].clone() }, c["limit"].clone(), json!(if c["at_least"] == true { "at least" } else { "at most" }), json!(if c["pass"] == true { "passed" } else { "failed" })]);
                }
            }
            // What is tested for the sequence as a whole.
            for c in list(v, "curves").filter(|c| !c["pass"].is_null()) {
                out.push(vec![Value::Null, Value::Null, Value::Null, c["compound"].clone(), json!("R2 of the curve"), c["fit"]["r2"].clone(), p["method"]["limits"].get("min_r2").cloned().unwrap_or(json!(0.995)), json!("at least"), json!(if c["pass"] == true { "passed" } else { "failed" })]);
            }
            for g in list(v, "repeats").filter(|g| !g["pass"].is_null()) {
                out.push(vec![Value::Null, Value::Null, Value::Null, g["compound"].clone(), json!(format!("Spread of runs {}, %", list(g, "runs").map(Value::to_string).collect::<Vec<_>>().join(" "))), g["rsd_percent"].clone(), p["method"]["limits"]["max_rsd_percent"].clone(), json!("at most"), json!(if g["pass"] == true { "passed" } else { "failed" })]);
            }
            for x in list(v, "problems") {
                let r = x["run"].as_u64().map_or(&Value::Null, |n| &v["runs"][n as usize - 1]);
                out.push(vec![x["run"].clone(), r["sample"].clone(), r["file"].clone(), Value::Null, json!(if x["problem"].as_str().is_some_and(|t| t.starts_with("measured in ")) { "Fits the method" } else if x["problem"].as_str().is_some_and(|t| t.starts_with("holds exactly")) { "Data of its own" } else { "Same signal as the standards" }), x["problem"].clone(), Value::Null, Value::Null, json!("failed")]);
            }
        }
        _ => {
            out.push(heads(&["Compound", "Run", "Sample", "Stated amount", "Response", "Amount found", "Error %", "Used", "c0", "c1", "c2", "R2", "Detection limit", "Quantitation limit", "Problem"]));
            for c in list(v, "curves") {
                let (f, k) = (&c["fit"], |i: usize| c["fit"]["coefficients"][i].clone());
                let curve = |mut row: Vec<Value>| { row.extend([k(0), k(1), k(2), f["r2"].clone(), f["lod"].clone(), f["loq"].clone(), c["problem"].clone()]); row };
                for q in list(c, "points") {
                    let r = q["run"].as_u64().map_or(&Value::Null, |n| &v["runs"][n as usize - 1]);
                    out.push(curve(vec![c["compound"].clone(), q["run"].clone(), r["sample"].clone(), q["amount"].clone(), q["response"].clone(), q["back"].clone(), q["error_percent"].clone(), json!(q["skipped"] != true && q["zero"] != true)]));
                }
                if list(c, "points").next().is_none() {
                    let why = if c["internal"] == true { json!("internal standard") } else { Value::Null };
                    out.push(curve(vec![c["compound"].clone(), Value::Null, why, Value::Null, Value::Null, Value::Null, Value::Null, Value::Null]));
                }
            }
        }
    }
    out
}

/// One table as plain CSV for whatever reads the output of this program.
pub fn text(p: &Value, v: &Value, what: &str) -> String {
    rows(p, v, what).iter().map(|r| r.iter().map(|c| cell(c, false)).collect::<Vec<_>>().join(",") + "\n").collect()
}

/// Writes one table to a new file.
pub fn write(p: &Value, v: &Value, what: &str, to: &str) -> Result<Value, String> {
    let tabs = to.to_lowercase().ends_with(".tsv");
    let rows = rows(p, v, what);
    let text = rows.iter().map(|r| r.iter().map(|c| cell(c, tabs)).collect::<Vec<_>>().join(if tabs { "\t" } else { "," })).collect::<Vec<_>>().join("\r\n");
    // The mark in front tells Excel that µ and é are written in UTF-8.
    write_new(to, &ENDINGS, format!("\u{feff}{text}").as_bytes())?;
    Ok(json!({ "saved": to, "rows": rows.len() - 1, "columns": rows[0], "verdict": crate::brief::verdict(v) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_in_a_table_can_run_as_a_formula() {
        for (v, want) in [(json!("-2+3+cmd|' C calc'!A0"), "'-2+3+cmd|' C calc'!A0"), (json!("=1+1"), "'=1+1"), (json!("@x"), "'@x"), (json!("a\n=b"), "\"a\n=b\""), (json!(-5), "-5"), (json!("-5"), "-5"), (json!("a\"b,c"), "\"a\"\"b,c\""), (json!(0.1), "0.1"), (json!(1.5e-9), "1.5e-9"), (json!(2.5e22), "2.5e+22"), (Value::Null, "")] {
            assert_eq!(cell(&v, false), want);
        }
        assert_eq!(cell(&json!("a\tb\n"), true), "a b ");
    }
}
