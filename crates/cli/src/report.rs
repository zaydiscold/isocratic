//! An offline, printable report. Take all tables and figures from one reading
//! so a file that changes halfway through cannot move peaks between pages.
use crate::{brief, look::{chart, escaped}, session::{self, Session}, table, tools};
use serde_json::{json, Value};
use std::fmt::Write;

const HEAD: &str = r#"<!doctype html>
<html lang="en"><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Isocratic | Sequence report</title>
<style>
body{margin:3em auto;max-width:74rem;padding:0 4%;color:#192d36;font:15px/1.45 system-ui,sans-serif}
header{border-top:5px solid #126857;padding:1em 0}small{color:#50626a}
h1,h2,h3{line-height:1.2;break-after:avoid}h2{margin-top:1.8em;border-bottom:1px solid #90a7ab;padding-bottom:.35em}
table{width:100%;border-collapse:collapse;font-size:.88em;font-variant-numeric:tabular-nums}
th,td{text-align:left;padding:.5em .4em;border-bottom:1px solid #d9e1e2;vertical-align:top}
th{color:#12594c;background:#edf5f4}tr,img{break-inside:avoid}img{display:block;width:100%;height:auto}
body,td,th{overflow-wrap:anywhere}pre{white-space:pre-wrap;font-size:.88em}
.alert{color:#9a3219;font-weight:600}section{margin:1em 0}
@media print{body{margin:0;padding:0;font-size:10pt}section{break-before:page}table{font-size:8pt}img{max-height:45vh}}
</style><body>"#;

fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => escaped(s),
        Value::Number(_) => brief::sig(v).to_string(),
        _ => escaped(&v.to_string()),
    }
}

// Pick headings by name. A run in millilitres and a run in minutes
// can have different columns in the same table.
fn grid(out: &mut String, title: &str, rows: &[Vec<Value>], fields: &[&str]) {
    if rows.len() < 2 { return }
    let columns: Vec<usize> = fields.iter().filter_map(|name| rows[0].iter().position(|v| v == *name)).collect();
    let _ = write!(out, "<h2>{title}</h2><table><thead><tr>");
    for i in &columns { let _ = write!(out, "<th>{}</th>", text(&rows[0][*i])); }
    out.push_str("</tr></thead><tbody>");
    for row in &rows[1..] {
        out.push_str(if row.last().is_some_and(|r| r == "failed") { "<tr class=alert>" } else { "<tr>" });
        for i in &columns { let _ = write!(out, "<td>{}</td>", text(&row[*i])); }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table>");
}

fn details(out: &mut String, name: &str, v: &Value) {
    if v.is_null() || v.as_array().is_some_and(Vec::is_empty) { return }
    let _ = write!(out, "<h3>{name}</h3><pre>");
    for line in session::plain(v).lines() { let _ = writeln!(out, "{}", escaped(line)); }
    out.push_str("</pre>");
}

pub fn html(s: &mut Session, a: &Value) -> Result<(String, Value), String> {
    let ((p, v), ids) = tools::changed(s, a)?;
    let unit = tools::word(&v, "amount_unit");
    let short = brief::sequence(&v, unit);
    let verdict = brief::verdict(&v);
    let mut out = String::from(HEAD);
    let _ = write!(out, "<header><small>Isocratic {} / Sequence report</small><h1>{}</h1><strong>{}</strong> · {} runs</header>",
        isocratic_core::VERSION, escaped(p["name"].as_str().unwrap_or("Chromatography results")), escaped(&verdict), ids.len());
    if a["changes"].is_array() { out.push_str("<p class=alert>Preview with proposed changes. The project has not changed.</p>") }
    if !s.guessed.is_null() { out.push_str("<p class=alert>Roles and amounts were inferred from file names. Check them before use.</p>") }
    for entry in p["trail"].as_array().into_iter().flatten().filter(|e| e["entry"]["action"] == "Opened with a problem") {
        let _ = write!(out, "<p class=alert>Earlier problem. {}</p>", text(&entry["entry"]["detail"]));
    }
    for f in v["failed_checks"].as_array().into_iter().flatten() {
        let _ = write!(out, "<p class=alert>{}</p>", escaped(&crate::words::failure(f)));
    }
    for n in short["not_tested"].as_array().into_iter().flatten() {
        let _ = write!(out, "<p>Not tested. {}</p>", text(n));
    }
    let _ = write!(out, "<p>Amount unit · {}. Empty cells indicate missing or inapplicable values. Values are rounded for display.</p>",
        if unit.is_empty() { "unspecified".into() } else { escaped(unit) });
    grid(&mut out, "Amounts", &table::rows(&p, &v, "amounts"), &["Run","Sample","Type","Compound","Amount","Unit","Note","Verdict"]);
    for (note, places) in brief::grouped(&v) {
        let _ = write!(out, "<p>{} ({})</p>", escaped(&note), escaped(&places.join(", ")));
    }
    let calibration = table::rows(&p, &v, "calibration");
    grid(&mut out, "Calibration", &calibration, &["Compound","Run","Stated amount","Response","Amount found","Error %","Used"]);
    grid(&mut out, "Curve by standard", &calibration, &["Compound","Run","c0","c1","c2","R2","Detection limit","Quantitation limit","Problem"]);
    for curve in v["curves"].as_array().into_iter().flatten() {
        for n in curve["notes"].as_array().into_iter().flatten().chain(Some(&curve["detection_note"])).filter(|n| n.is_string()) {
            let _ = write!(out, "<p>{} · {}</p>", text(&curve["compound"]), text(n));
        }
    }
    grid(&mut out, "System suitability and checks", &table::rows(&p, &v, "checks"), &["Run","Sample","Compound","Check","Value","Limit is","Limit","Result"]);
    details(&mut out, "Repeated injections", &v["repeats"]);
    details(&mut out, "Content uniformity", &v["uniformity"]);
    details(&mut out, "Hand edits", &v["edits"]);
    details(&mut out, "Method settings supplied", &p["method"]);
    for (i, r) in v["runs"].as_array().into_iter().flatten().enumerate() {
        let n = i + 1;
        let _ = write!(out, "<section><h2>Run {n} · {}</h2><p>{} · {} · {}</p><small>Retention in {}, height in {}, area in {}</small>",
            text(&r["sample"]), text(&r["file"]), text(&r["signal"]), text(&r["role"]), escaped(brief::along(r)), text(&r["units"]), text(&r["area_unit"]));
        details(&mut out, "Sample verdict", &r["verdict"]);
        if a["charts"] != false {
            let svg = chart(s, &p, &v, &ids, n)?;
            let _ = write!(out, "<img alt=\"Chromatogram for run {n}\" src=\"data:image/svg+xml;base64,{svg}\">");
        }
        let mut peaks = vec![vec![json!("Peak"),json!("Retention"),json!("Area"),json!("Height"),json!("Resolution"),json!("Tailing"),json!("Plates"),json!("Baseline")]];
        for (k, q) in r["peaks"].as_array().into_iter().flatten().enumerate() {
            let mut row = vec![json!(k + 1)];
            row.extend(["retention_min","area","height","resolution","tailing","plates","kind"].map(|k| q[k].clone()));
            peaks.push(row);
        }
        grid(&mut out, "Peaks", &peaks, &["Peak","Retention","Area","Height","Resolution","Tailing","Plates","Baseline"]);
        if r["related"].is_object() {
            let mut related = r["related"].clone();
            for peak in related["peaks"].as_array_mut().into_iter().flatten() {
                if let Some(k) = peak["peak"].as_u64() { peak["peak"] = json!(k + 1) }
            }
            details(&mut out, "Impurities", &related);
        }
        for item in r["amounts"].as_array().into_iter().flatten() { details(&mut out, "Preparation", &item["prepared"]); }
        out.push_str("</section>");
    }
    out.push_str("</body></html>\n");
    Ok((out, json!({"verdict":verdict,"runs":ids.len(),"failed":v["failed"],"passed":v["passed"]})))
}

pub fn save(s: &mut Session, a: &Value) -> Result<Value, String> {
    let to = tools::word(a, "save_as");
    session::may_write(to, &["html"])?;
    let (html, mut result) = html(s, a)?;
    session::write_new(to, &["html"], html.as_bytes())?;
    result["saved"] = json!(to);
    Ok(result)
}
