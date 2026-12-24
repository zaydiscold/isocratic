//! Diode-array spectra from the terminal and for agents.
use crate::{schema::{above_zero, injection, number, text}, session::{settings, tidy, Session}};
use serde_json::{json, Value};
use std::process::exit;

const USE: &str = "isocratic spectra <file> [--at min] [--nm nm] [--width nm] [--blank file] [--json]

  Without options: whether each peak keeps one spectrum from front to tail.
  --at <min>      The spectrum at this time, less the background under its peak
  --nm <nm>       The peaks as measured at this wavelength
  --width <nm>    How many nm around it to average. 4 when left out
  --blank <file>  A run of the solvent alone. Its spectra are taken away first";

pub fn run(args: &[String]) {
    let (mut o, mut files, mut machine, mut i) = (json!({}), vec![], false, 0);
    while let Some(a) = args.get(i) {
        i += 1;
        match a.as_str() {
            "--json" => machine = true,
            "--at" | "--nm" | "--width" => match args.get(i).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()) {
                Some(v) => (o[&a[2..]], i) = (json!(v), i + 1),
                None => wrong(&format!("{a} needs a number")),
            },
            "--blank" => match args.get(i) {
                Some(v) => (o["blank"], i) = (json!(v), i + 1),
                None => wrong("--blank needs a file"),
            },
            _ if a.starts_with("--") => wrong(&format!("there is no option {a} here")),
            _ => files.push(a.as_str()),
        }
    }
    let [file] = files[..] else { wrong("name one file") };
    match read(&mut Session::default(), file, &o) {
        Ok(v) => {
            use std::io::Write;
            let text = if machine { format!("{}\n", crate::quiet(&v.to_string())) } else { words(&v).split('\n').map(tidy).collect::<Vec<_>>().join("\n") };
            let _ = std::io::stdout().write_all(text.as_bytes());
        }
        Err(e) => {
            eprintln!("isocratic: {}", tidy(&e));
            exit(1);
        }
    }
}

/// The answer for a person: a few lines, then one per peak.
fn words(v: &Value) -> String {
    let n = |x: &Value, d: usize| x.as_f64().map_or("-".into(), |f| format!("{f:.d$}"));
    let nm = |x: &Value| x.as_f64().map_or("-".into(), |f| ((f * 100.0).round() / 100.0).to_string());
    let t = |x: &Value| x.as_str().unwrap_or("").to_string();
    let u = t(&v["units"]);
    let mut out = format!("{}  {}\n{} spectra from {} to {} min, {} wavelengths from {} to {} nm\n", t(&v["file"]), t(&v["sample"]), v["spectra"], n(&v["from_min"], 3), n(&v["to_min"], 3), v["wavelengths"], nm(&v["from_nm"]), nm(&v["to_nm"]));
    out += &format!("Highest point {} {u} at {} min and {} nm\n", n(&v["highest"], 3), n(&v["highest_at_min"], 3), nm(&v["highest_nm"]));
    for note in v["file_notes"].as_array().into_iter().flatten() {
        out += &format!("Note: {}\n", t(note));
    }
    if let Some(s) = v["spectrum"].as_object() {
        let tops: Vec<String> = s["tops_nm"].as_array().into_iter().flatten().map(nm).collect();
        out += &format!("\nSpectrum at {} min, less {}\nAbsorbs most at {} nm: {} {u}. Tops at: {} nm\n", n(&s["at_min"], 3), t(&s["taken_away"]), nm(&s["highest_nm"]), n(&s["highest"], 2), if tops.is_empty() { "none, it only falls or rises".into() } else { tops.join(", ") });
        let (start, step, values) = (s["start_nm"].as_f64().unwrap_or(0.0), s["step_nm"].as_f64().unwrap_or(1.0), s["values"].as_array().cloned().unwrap_or_default());
        let every = values.len().div_ceil(30).max(1);
        out += &format!("{:>8}  {u:>9}\n", "nm");
        for (i, x) in values.iter().enumerate().step_by(every) {
            out += &format!("{:>8}  {:>9}\n", nm(&s.get("nms").and_then(|w| w.get(i)).cloned().unwrap_or(json!(start + step * i as f64))), n(x, 2));
        }
    }
    if let Some(p) = v["peaks"].as_array() {
        out += &format!("\nPeaks at {}\n{:>8}  {:>10}  {:>7}  {:>10}\n", t(&v["measured_at"]), "min", "area", "area %", "height");
        for p in p {
            out += &format!("{:>8}  {:>10}  {:>7}  {:>10}\n", n(&p["retention_min"], 3), n(&p["area"], 2), n(&p["area_percent"], 2), n(&p["height"], 2));
        }
    }
    if let Some(p) = v["evenness"].as_array() {
        out += &format!("\nDoes each peak keep one spectrum from front to tail? Judged from {} to {} nm.\nTaken away first: {}.\n\n", nm(&v["judged_nm"][0]), nm(&v["judged_nm"][1]), t(&v["taken_away"]));
        for p in p {
            out += &format!("{:>8} min  {}\n              {}\n", n(&p["at_min"], 3), t(&p["word"]), t(&p["why"]));
        }
        if p.is_empty() {
            out += "No peak found.\n";
        }
        out += &format!("\n{}{}\n", v["advice"].as_str().map_or(String::new(), |a| format!("{a}\n")), t(&v["cannot_see"]));
    }
    out
}

fn wrong(what: &str) -> ! {
    eprintln!("isocratic: {what}\n\n{USE}");
    exit(2)
}

pub const ABOUT: &str = "Look at the diode-array spectra of a run. For each peak it says whether the spectrum keeps one shape from front to tail: Even, Uneven, Mixed (more than one substance seems to come out) or Too small to say, with the reason. Pass on the reason and cannot_see with the word. Even is not proof that a peak is one substance. With \"at\" it gives the spectrum at that time, with \"nm\" the peaks measured at that wavelength.";
pub fn takes() -> Value {
    let archive = json!({ "type": ["integer", "string"], "minimum": 1, "description": "Which run of the blank's file, when that holds several" });
    json!({
        "file": text("Path to a .uv or .dx file, a ChemStation .D folder, or text with one column per wavelength"), "injection": injection(),
        "at": number("Time in minutes to give the spectrum at"), "nm": above_zero("Wavelength in nm to measure the peaks at"), "width": above_zero("How many nm around that wavelength to average. Default 4"),
        "blank": text("Path to a run of the solvent alone, recorded the same way. Its spectra are taken away first, which a gradient run needs for a sound answer"), "blank_injection": archive,
        "from": number("Leave out peaks before this time"), "to": number("Leave out peaks after this time"),
    })
}

/// Short answers: what the run holds, then only what was asked.
pub fn read(s: &mut Session, file: &str, o: &Value) -> Result<Value, String> {
    let run = s.raw(file)?;
    let id = run["id"].clone();
    // The choice belonged to that file. The blank has its own.
    s.injection = o["blank_injection"].clone();
    let blank = match o["blank"].as_str() {
        Some(b) => s.raw(b)?["id"].clone(),
        None => Value::Null,
    };
    if !blank.is_null() && blank == id {
        return Err("a run cannot be its own blank".into());
    }
    let mut out = s.engine.call("highest", json!({ "run": id, "blank": blank }), &[])?;
    (out["file"], out["sample"]) = (run["file"].clone(), run["sample"].clone());
    if let Some(n) = run["notes"].as_array().filter(|n| !n.is_empty()) {
        out["file_notes"] = json!(n);
    }
    let mut signal = json!(0);
    if let Some(nm) = o["nm"].as_f64() {
        let width = o["width"].as_f64().unwrap_or(4.0);
        signal = s.engine.call("bands", json!({ "run": id, "bands": [{ "nm": nm, "width": width }] }), &[])?["first"].clone();
    } else if !o["width"].is_null() {
        return Err("a width needs a wavelength to go with it".into());
    }
    let mut v = s.engine.call("process", json!({ "method": { "integration": settings(o) }, "runs": [{ "id": id, "signal": signal }] }), &[])?;
    let peaks = v["runs"][0]["peaks"].take();
    if let Some(at) = o["at"].as_f64() {
        // The background is the straight line under the peak, when there is one at this time.
        let under = peaks.as_array().into_iter().flatten().find(|p| p["start_min"].as_f64() <= Some(at) && Some(at) <= p["end_min"].as_f64());
        let between = under.map(|p| json!([p["start_min"], p["end_min"]])).unwrap_or(Value::Null);
        let mut one = s.engine.call("spectrum", json!({ "run": id, "blank": blank, "at_min": at, "between": between }), &[])?;
        if one["taken_away"].is_null() {
            one["taken_away"] = json!("nothing, because no peak was found at this time");
        }
        out["spectrum"] = one;
    }
    if !o["nm"].is_null() {
        let keep = ["retention_min", "area", "area_percent", "height", "start_min", "end_min", "signal_to_noise", "warnings"];
        out["measured_at"] = s.engine.call("band", json!({ "run": id, "nm": o["nm"], "width": o["width"].as_f64().unwrap_or(4.0) }), &[])?["name"].clone();
        out["peaks"] = peaks.as_array().into_iter().flatten().map(|p| Value::Object(keep.iter().filter(|k| !p[**k].is_null()).map(|k| (k.to_string(), p[*k].clone())).collect())).collect();
    }
    if o["at"].is_null() && o["nm"].is_null() {
        let spans: Vec<Value> = peaks.as_array().into_iter().flatten().map(|p| json!({ "start_min": p["start_min"], "retention_min": p["retention_min"], "end_min": p["end_min"] })).collect();
        let e = s.engine.call("evenness", json!({ "run": id, "blank": blank, "peaks": spans, "short": true }), &[])?;
        let keep = ["at_min", "word", "mismatch_percent", "noise_percent", "differs_nm"];
        out["evenness"] = e["peaks"].as_array().into_iter().flatten().map(|p| {
            let mut row: serde_json::Map<String, Value> = keep.iter().map(|k| (k.to_string(), p[*k].clone())).collect();
            let mut why = p["why"].as_str().unwrap_or("").to_string();
            if p["peak"].is_null() {
                why.push_str(" The trace shows no peak here, only the spectra do.");
            }
            row.insert("why".into(), json!(why));
            Value::Object(row)
        }).collect();
        if !e["advice"].is_null() {
            out["advice"] = e["advice"].clone();
        }
        (out["taken_away"], out["judged_nm"], out["cannot_see"]) = (e["taken_away"].clone(), e["judged_nm"].clone(), e["cannot_see"].clone());
    }
    Ok(out)
}
