//! What the terminal commands and the agent tools have in common.
use isocratic_core::{engine::Engine, export::base64 as to_base64};
use serde_json::{json, Value};
use std::{fmt::Write, fs, io::Write as _, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Default)]
pub struct Session {
    pub engine: Engine,
    /// "minutes" or "seconds", for text files that do not say.
    pub time_unit: Value,
}

fn load(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn from_base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6 | v as u32) & 0xFF_FFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// The time now, as in 2026-12-22T17:05:09Z.
fn now() -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // Days since 1970 to a date, counting years from March so that leap days come last.
    let days = (s / 86_400) as i64 + 719_468;
    let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * day + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    format!("{:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z", year + era * 400 + (month <= 2) as i64, day - (153 * m + 2) / 5 + 1, s / 3600 % 24, s / 60 % 60, s % 60)
}

/// The run without its points, which are long.
fn summary(run: &Value) -> Value {
    let mut r = run.clone();
    for (i, s) in r["signals"].as_array_mut().into_iter().flatten().enumerate() {
        s["signal"] = json!(i);
        let v: Vec<f64> = s["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let (start, step) = (s["start_min"].as_f64().unwrap_or(0.0), s["step_min"].as_f64().unwrap_or(0.0));
        s["points"] = json!(v.len());
        s["end_min"] = json!(start + step * v.len().saturating_sub(1) as f64);
        s["lowest"] = json!(v.iter().cloned().fold(f64::MAX, f64::min));
        s["highest"] = json!(v.iter().cloned().fold(f64::MIN, f64::max));
        s["instrument_peaks"] = json!(s["vendor"].as_array().map_or(0, Vec::len));
        if let Some(o) = s.as_object_mut() {
            o.remove("values");
            o.remove("vendor");
        }
    }
    r
}

impl Session {
    /// The files that make up one run, traces first. A ChemStation run is a folder with one file per
    /// detector signal, and sometimes the report its own software made.
    fn parts(file: &Path) -> Result<(Vec<PathBuf>, Option<PathBuf>), String> {
        if !file.is_dir() {
            return Ok((vec![file.to_path_buf()], None));
        }
        let mut all: Vec<PathBuf> = fs::read_dir(file).map_err(|e| format!("{}: {e}", file.display()))?.flatten().map(|e| e.path()).collect();
        all.sort();
        let traces: Vec<PathBuf> = all.iter().filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ch"))).cloned().collect();
        if traces.is_empty() {
            return Err(format!("{}: no .ch trace inside", file.display()));
        }
        let named = |n: &str| all.iter().find(|p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n))).cloned();
        Ok((traces, named("Result.xml").or_else(|| named("Report.TXT"))))
    }

    fn raw(&mut self, file: &str) -> Result<Value, String> {
        let unit = self.time_unit.clone();
        self.raw_in(file, &unit)
    }

    fn raw_in(&mut self, file: &str, unit: &Value) -> Result<Value, String> {
        let (traces, report) = Self::parts(Path::new(file))?;
        let mut run = Value::Null;
        for path in traces {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            run = self.engine.call("open", json!({ "name": name, "join": run["id"], "time_unit": unit }), &load(&path)?).map_err(|e| format!("{file}: {e}"))?;
        }
        if let Some(r) = report {
            let mut v = self.engine.call("report", json!({ "run": run["id"] }), &load(&r)?)?;
            for (s, peaks) in run["signals"].as_array_mut().into_iter().flatten().zip(v["vendor"].as_array_mut().into_iter().flatten()) {
                s["vendor"] = peaks.take();
            }
        }
        Ok(run)
    }

    fn id(run: &Value) -> u32 {
        run["id"].as_u64().map_or(0, |i| i as u32)
    }

    pub fn open(&mut self, file: &str) -> Result<Value, String> {
        self.raw(file).map(|r| summary(&r))
    }

    pub fn trace(&mut self, file: &str, signal: &Value) -> Result<String, String> {
        let r = self.raw(file)?;
        let s = &r["signals"][self.engine.which(Self::id(&r), signal)?];
        let (a, d) = (s["start_min"].as_f64().unwrap_or(0.0), s["step_min"].as_f64().unwrap_or(0.0));
        let mut t = format!("minutes,{}\n", s["units"].as_str().unwrap_or("signal"));
        for (i, v) in s["values"].as_array().into_iter().flatten().enumerate() {
            let _ = writeln!(t, "{:.6},{v}", a + d * i as f64);
        }
        Ok(t)
    }

    /// Part of a trace in few enough points to read. Every stretch keeps its lowest and highest
    /// point, so a narrow peak cannot vanish.
    pub fn sketch(&mut self, file: &str, o: &Value) -> Result<Value, String> {
        let r = self.raw(file)?;
        let i = self.engine.which(Self::id(&r), &o["signal"])?;
        let s = &r["signals"][i];
        let v: Vec<f64> = s["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let (start, step) = (s["start_min"].as_f64().unwrap_or(0.0), s["step_min"].as_f64().unwrap_or(1.0));
        let near = |k: &str, other: f64| (((o[k].as_f64().unwrap_or(other) - start) / step).round().max(0.0) as usize).min(v.len() - 1);
        let (a, b) = (near("from", start), near("to", f64::MAX));
        if a >= b {
            return Err("that stretch holds no points".into());
        }
        let most = o["points"].as_f64().unwrap_or(400.0).clamp(10.0, 5000.0) as usize;
        let per = (2 * (b - a + 1)).div_ceil(most);
        let mut points: Vec<usize> = vec![];
        for (k, c) in v[a..=b].chunks(if per <= 2 { 1 } else { per }).enumerate() {
            let at = a + k * if per <= 2 { 1 } else { per };
            let by = |x: &(usize, &f64), y: &(usize, &f64)| x.1.total_cmp(y.1);
            let (lo, hi) = (c.iter().enumerate().min_by(by).map_or(0, |x| x.0), c.iter().enumerate().max_by(by).map_or(0, |x| x.0));
            points.push(at + lo.min(hi));
            if lo != hi {
                points.push(at + lo.max(hi));
            }
        }
        let list: Vec<Value> = points.iter().map(|&k| json!([((start + k as f64 * step) * 1e5).round() / 1e5, v[k]])).collect();
        Ok(json!({ "file": r["file"], "signal": i, "name": s["name"], "units": s["units"], "of_points": b - a + 1, "points": list }))
    }

    pub fn peaks(&mut self, file: &str, o: &Value) -> Result<Value, String> {
        let r = self.raw(file)?;
        let mut v = self.engine.call("process", json!({ "method": { "integration": settings(o), "void_min": o["void"] }, "runs": [{ "id": r["id"], "signal": o["signal"] }] }), &[])?;
        let mut run = v["runs"][0].take();
        let i = self.engine.which(Self::id(&r), &o["signal"])?;
        (run["signal"], run["units"]) = (r["signals"][i]["name"].clone(), r["signals"][i]["units"].clone());
        (run["peak_width_min"], run["widening"]) = (v["peak_width_min"].take(), v["widening"].take());
        if let Some(notes) = r["notes"].as_array().filter(|n| !n.is_empty()) {
            run["file_notes"] = json!(notes);
        }
        if let Some(o) = run.as_object_mut() {
            // One run by itself has no compounds, amounts or limits.
            o.remove("amounts");
            o.remove("checks");
        }
        Ok(run)
    }

    pub fn demo(&mut self) -> Result<Value, String> {
        let d = self.engine.call("demo", Value::Null, &[])?;
        let runs: Vec<Value> = d["runs"].as_array().into_iter().flatten().map(|r| json!({ "id": r["run"]["id"], "role": r["role"], "amount": r["amount"] })).collect();
        self.engine.call("process", json!({ "method": d["method"], "runs": runs }), &[])
    }

    /// Opens every file a project names and checks each against its stored fingerprint.
    /// A project written by hand that says nothing about a dilution gets the one its file states.
    fn gather(&mut self, p: &Value, home: &Path) -> Result<(Vec<Value>, Vec<String>), String> {
        let by_hand = !has_trail(p);
        let mut demo: Option<Value> = None;
        let (mut runs, mut changed) = (vec![], vec![]);
        for r in p["runs"].as_array().ok_or("the project lists no runs")? {
            let name = r["file"].as_str().ok_or("a run has no file name")?;
            let opened = if let Some(d) = r["data"].as_str() {
                self.engine.call("open", json!({ "name": name, "time_unit": r["time_unit"] }), &from_base64(d).ok_or_else(|| format!("{name}: stored data is damaged"))?)?
            } else if let Some(i) = r["demo"].as_u64() {
                if demo.is_none() {
                    demo = Some(self.engine.call("demo", Value::Null, &[])?);
                }
                demo.as_ref().map(|d| d["runs"][i as usize]["run"].clone()).filter(|v| !v.is_null()).ok_or("no such demo run")?
            } else {
                self.raw_in(&home.join(r["path"].as_str().unwrap_or(name)).to_string_lossy(), &r["time_unit"])?
            };
            if r["sha256"].as_str().is_some_and(|h| opened["sha256"] != h) {
                changed.push(name.to_string());
            }
            for part in r["also"].as_array().into_iter().flatten() {
                let file = part["file"].as_str().unwrap_or("file");
                let bytes = part["data"].as_str().and_then(from_base64).ok_or_else(|| format!("{file}: stored data is damaged"))?;
                let run = self.engine.call("open", json!({ "name": file, "join": opened["id"] }), &bytes)?;
                if run["also"].as_array().and_then(|a| a.last()).is_none_or(|p| p["sha256"] != part["sha256"]) {
                    changed.push(file.to_string());
                }
            }
            let mut item = r.clone();
            item["id"] = opened["id"].clone();
            let sample = matches!(r["role"].as_str(), None | Some("" | "unknown" | "sample"));
            let made = r["prep"]["volumes"].as_array().is_some_and(|v| v.iter().any(Value::is_array));
            if let Some(d) = opened["hints"]["dilution"].as_f64().filter(|d| *d > 0.0 && *d != 1.0 && by_hand && sample && !made && r["dilution"].is_null()) {
                item["dilution"] = json!(d);
            }
            runs.push(item);
        }
        Ok((runs, changed))
    }

    /// What the engine needs for this project, once it is clear that nothing in it was changed.
    pub fn ready(&mut self, p: &Value, home: &Path) -> Result<Value, String> {
        if has_trail(p) {
            if let Some(problem) = self.engine.call("verify", p.clone(), &[])?["problem"].as_str() {
                return Err(format!("this project cannot be trusted: {problem}. If you changed it on purpose, take out its \"trail\" and process it as a new project"));
            }
        }
        let (runs, changed) = self.gather(p, home)?;
        if !changed.is_empty() {
            return Err(format!("these files changed since the project was saved: {}", changed.join(", ")));
        }
        Ok(json!({ "method": p.get("method").cloned().unwrap_or(json!({})), "runs": runs, "saved": has_trail(p) }))
    }

    pub fn process(&mut self, p: &Value, home: &Path) -> Result<Value, String> {
        let ask = self.ready(p, home)?;
        let runs = ask["runs"].clone();
        let mut out = self.engine.call("process", ask, &[])?;
        for ((run, asked), said) in out["runs"].as_array_mut().into_iter().flatten().zip(runs.as_array().into_iter().flatten()).zip(p["runs"].as_array().into_iter().flatten()) {
            if said["dilution"].is_null() && !asked["dilution"].is_null() {
                if let Some(n) = run["notes"].as_array_mut() {
                    n.push(json!(format!("Diluted {} times, as the file says. Set \"dilution\" to change that", asked["dilution"])));
                }
                run["dilution"] = asked["dilution"].clone();
            }
        }
        Ok(out)
    }

    /// Writes a project that opens in the app with every file inside it and its own audit trail, for
    /// a person to look through. Never replaces a file.
    pub fn save(&mut self, p: &Value, home: &Path, to: &str, who: &str) -> Result<Value, String> {
        let result = self.process(p, home)?;
        let mut trail: Vec<Value> = p["trail"].as_array().cloned().unwrap_or_default();
        let mut add = |s: &mut Self, action: &str, detail: String, contents: Value| -> Result<(), String> {
            let mut entry = json!({ "action": action, "detail": detail, "who": who, "when": now(), "engine": isocratic_core::VERSION });
            if contents.is_string() {
                entry["contents"] = contents;
            }
            let last = trail.last().map_or(json!(""), |t| t["hash"].clone());
            trail.push(s.engine.call("record", json!({ "previous": last, "entry": entry }), &[])?);
            Ok(())
        };
        let mut runs = vec![];
        for (r, done) in p["runs"].as_array().into_iter().flatten().zip(result["runs"].as_array().into_iter().flatten()) {
            let mut r = r.clone();
            // What the file said and the sums used has to be in the project too.
            if !done["dilution"].is_null() {
                r["dilution"] = done["dilution"].clone();
                add(self, "Set dilution", format!("{}: {} times, as the file says", done["file"].as_str().unwrap_or(""), done["dilution"]), Value::Null)?;
            }
            if r["data"].is_null() && r["demo"].is_null() {
                let file = home.join(r["path"].as_str().or(r["file"].as_str()).unwrap_or_default());
                let (traces, report) = Self::parts(&file)?;
                if report.is_some() {
                    let run = self.raw(&file.to_string_lossy())?;
                    r["vendor"] = run["signals"].as_array().into_iter().flatten().map(|s| s.get("vendor").cloned().unwrap_or(json!([]))).collect();
                }
                let folder = file.is_dir().then(|| file.file_name().map(|n| format!("{}/", n.to_string_lossy()))).flatten().unwrap_or_default();
                let mut parts = vec![];
                for t in &traces {
                    let (name, bytes) = (format!("{folder}{}", t.file_name().unwrap_or_default().to_string_lossy()), load(t)?);
                    let opened = self.engine.call("open", json!({ "name": name }), &bytes)?;
                    parts.push(json!({ "file": name, "sha256": opened["sha256"], "data": to_base64(&bytes) }));
                    self.engine.call("close", json!({ "id": opened["id"] }), &[])?;
                }
                let list: Vec<String> = parts.iter().map(|x| format!("{} ({})", x["file"].as_str().unwrap_or(""), &x["sha256"].as_str().unwrap_or("")[..12])).collect();
                let first = parts.remove(0);
                (r["file"], r["sha256"], r["data"], r["also"]) = (first["file"].clone(), first["sha256"].clone(), first["data"].clone(), json!(parts));
                r.as_object_mut().map(|o| o.remove("path"));
                add(self, "Open file", list.join(", "), Value::Null)?;
            }
            runs.push(r);
        }
        let method = p.get("method").cloned().unwrap_or(json!({}));
        let sealed = self.engine.call("seal", json!({ "method": method, "runs": runs }), &[])?;
        add(self, "Save project", format!("Prepared by {who}"), sealed["contents"].clone())?;
        let path = Path::new(to);
        let name = path.file_stem().map_or("Project".into(), |n| n.to_string_lossy().into_owned());
        let body = json!({ "format": "isocratic-project", "version": 1, "name": name, "method": method, "runs": runs, "trail": trail });
        let mut out = fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { format!("{to} already exists. Choose another name") } else { format!("{to}: {e}") })?;
        out.write_all(body.to_string().as_bytes()).map_err(|e| format!("{to}: {e}"))?;
        Ok(json!({ "saved": to, "runs": runs.len(), "passed": result["passed"], "failed": result["failed"], "trail_entries": trail.len() }))
    }

    pub fn project(file: &str) -> Result<Value, String> {
        serde_json::from_slice(&load(Path::new(file))?).map_err(|e| format!("{file}: {e}"))
    }

    pub fn process_file(&mut self, file: &str) -> Result<Value, String> {
        self.process(&Self::project(file)?, Path::new(file).parent().unwrap_or(Path::new(".")))
    }

    pub fn verify_file(&mut self, file: &str) -> Result<Value, String> {
        let p = Self::project(file)?;
        let (_, changed) = self.gather(&p, Path::new(file).parent().unwrap_or(Path::new(".")))?;
        let sound = self.engine.call("verify", p.clone(), &[])?;
        let mut problems: Vec<String> = sound["problem"].as_str().map(String::from).into_iter().collect();
        if !changed.is_empty() {
            problems.push(format!("these files changed: {}", changed.join(", ")));
        }
        if !problems.is_empty() {
            return Err(format!("cannot vouch for this project: {}", problems.join(". Also, ")));
        }
        let trail = p["trail"].as_array().map_or(&[][..], Vec::as_slice);
        // Problems found when it was opened earlier stay in the trail for good.
        let earlier: Vec<&Value> = trail.iter().filter(|t| t["entry"]["action"] == "Opened with a problem").map(|t| &t["entry"]["detail"]).collect();
        Ok(json!({ "intact": true, "entries": trail.len(), "files": p["runs"].as_array().map_or(0, Vec::len), "earlier_problems": earlier }))
    }

    pub fn compare(&mut self, file: &str, o: &Value) -> Result<Value, String> {
        let r = self.raw(file)?;
        self.engine.call("compare", json!({ "run": r["id"], "integration": settings(o) }), &[])
    }
}

/// Whether a program wrote this project. One written by hand has no trail yet.
fn has_trail(p: &Value) -> bool {
    p["trail"].as_array().is_some_and(|t| !t.is_empty())
}

/// The options of `peaks` as the engine's own settings. What is not given stays automatic.
pub fn settings(o: &Value) -> Value {
    let mut set = json!({});
    for (word, field) in [("width", "peak_width_min"), ("widening", "widening"), ("from", "from_min"), ("to", "to_min"), ("min_height", "min_height"), ("slope", "slope"), ("overlap", "overlap")] {
        if !o[word].is_null() {
            set[field] = o[word].clone();
        }
    }
    set
}

/// What a person wants to see first, in this order. Other fields follow by name.
const ORDER: [&str; 50] = [
    "file", "run", "action", "compound", "sample", "format", "method", "signal", "name", "peak", "retention_min", "amount", "content", "label_claim", "percent_of_label", "back", "response", "their_area", "our_area", "area_difference_percent", "on_their_baseline_percent", "height_difference_percent", "area_share_percent",
    "error_percent", "area", "area_percent", "height", "width_half_min", "kind", "resolution", "tailing", "asymmetry", "plates", "signal_to_noise", "retention_factor", "start_min", "end_min", "check", "value", "limit", "at_least", "pass",
    "units", "points", "lowest", "highest", "count", "mean", "rsd_percent", "peaks",
];
/// Detail for programs. `--json` has all of it.
const HIDDEN: [&str; 15] = ["id", "sha256", "baseline", "baseline_curve", "outline", "noise_span", "noise_widths", "peak_to_valley", "shoulders", "engine", "hints", "also", "gaps", "zero", "bracket"];

/// Readable text for the terminal: lists of alike objects become tables, with longer remarks below.
pub fn plain(v: &Value) -> String {
    let mut out = String::new();
    let mut v = v.clone();
    for a in v["runs"].as_array_mut().into_iter().flatten().flat_map(|r| r["amounts"].as_array_mut().into_iter().flatten()).filter_map(Value::as_object_mut) {
        // The content belongs in the same row as the amount it comes from.
        if let Some(Value::Object(p)) = a.remove("prepared") {
            a.extend(p.into_iter().map(|(k, x)| if k == "sum" { (k, json!([x])) } else { (k, x) }));
        }
    }
    write_plain(&v, 0, &mut out);
    out
}

fn cell(v: &Value) -> String {
    match v {
        Value::Null => "".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0);
            // Three places suit most numbers here. Small ones keep three digits that say something.
            if f == 0.0 { "0".into() } else if f.abs() >= 1000.0 { format!("{f:.0}") } else if f.abs() >= 0.1 { format!("{f:.3}") } else if f.abs() >= 1e-5 { format!("{f:.*}", (2.0 - f.abs().log10().floor()) as usize) } else { format!("{f:.2e}") }
        }
        Value::Array(a) => a.iter().map(cell).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    }
}

/// Percentages need no more than two places, however small.
fn named(key: &str, v: &Value) -> String {
    match v.as_f64() {
        Some(f) if key.ends_with("percent") => format!("{:.2}", if f.abs() < 0.005 { 0.0 } else { f }),
        _ => cell(v),
    }
}

fn is_table(v: &Value) -> bool {
    v.as_array().is_some_and(|a| a.first().is_some_and(Value::is_object))
}

fn sorted<'a>(keys: impl Iterator<Item = &'a String>) -> Vec<&'a str> {
    let mut keys: Vec<&str> = keys.map(String::as_str).filter(|k| !HIDDEN.contains(k)).collect();
    keys.sort_by_key(|k| ORDER.iter().position(|o| o == k).unwrap_or(ORDER.len()));
    keys.dedup();
    keys
}

fn write_plain(v: &Value, pad: usize, out: &mut String) {
    let gap = " ".repeat(pad);
    match v {
        Value::Object(o) => {
            let nested = |x: &Value| x.is_object() || is_table(x);
            let keys = sorted(o.keys());
            for k in keys.iter().filter(|k| !nested(&o[**k]) && !o[**k].is_null()) {
                match o[*k].as_array().filter(|a| a.iter().any(Value::is_string)) {
                    Some(a) => a.iter().for_each(|t| { let _ = writeln!(out, "{gap}{k}: {}", cell(t)); }),
                    None if o[*k].as_array().is_some_and(Vec::is_empty) => {}
                    None => { let _ = writeln!(out, "{gap}{k}: {}", named(k, &o[*k])); }
                }
            }
            for k in keys.iter().filter(|k| nested(&o[**k])) {
                let _ = writeln!(out, "{gap}{k}");
                write_plain(&o[*k], pad + 2, out);
            }
        }
        Value::Array(a) => {
            let flat = a.iter().all(|x| x.as_object().is_some_and(|o| o.values().all(|y| !y.is_object() && !is_table(y))));
            if !flat {
                for x in a {
                    write_plain(x, pad, out);
                    out.push('\n');
                }
                return;
            }
            let mut all: Vec<&String> = a.iter().filter_map(Value::as_object).flat_map(|o| o.keys()).collect();
            all.sort();
            all.dedup();
            let wordy = |k: &str| a.iter().any(|x| x[k].as_array().is_some_and(|l| l.iter().any(Value::is_string)));
            let bare = |k: &str| a.iter().all(|x| x[k].is_null() || x[k] == json!([]) || k == "manual" && x[k] == false);
            let (long, keys): (Vec<&str>, Vec<&str>) = sorted(all.into_iter()).into_iter().filter(|k| !bare(k)).partition(|k| wordy(k));
            let rows: Vec<Vec<String>> = a.iter().map(|x| keys.iter().map(|k| named(k, &x[*k])).collect()).collect();
            let wide: Vec<usize> = keys.iter().enumerate().map(|(i, k)| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0).max(k.len())).collect();
            let line = |c: &[String]| c.iter().zip(&wide).map(|(s, w)| format!("{s:>w$}")).collect::<Vec<_>>().join("  ");
            let _ = writeln!(out, "{gap}{}", line(&keys.iter().map(|k| k.to_string()).collect::<Vec<_>>()).trim_end());
            for r in &rows {
                let _ = writeln!(out, "{gap}{}", line(r).trim_end());
            }
            for (x, r) in a.iter().zip(&rows) {
                for text in long.iter().flat_map(|k| x[*k].as_array().into_iter().flatten()) {
                    let _ = writeln!(out, "{gap}  {} {}: {}", keys.first().unwrap_or(&""), r.first().map_or("", String::as_str), cell(text));
                }
            }
        }
        x => {
            let _ = writeln!(out, "{gap}{}", cell(x));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_files_come_back_byte_for_byte() {
        for n in 0..70 {
            let b: Vec<u8> = (0..n).map(|i| (i * 37 + n) as u8).collect();
            assert_eq!(from_base64(&to_base64(&b)).unwrap(), b);
        }
        assert_eq!(to_base64(b"Man"), "TWFu");
        assert_eq!(to_base64(b"M"), "TQ==");
    }

    #[test]
    fn small_numbers_keep_their_digits() {
        for (v, want) in [(0.0, "0"), (12.3456, "12.346"), (0.012345, "0.0123"), (0.00012345, "0.000123"), (12345.6, "12346"), (1e-9, "1.00e-9")] {
            assert_eq!(cell(&json!(v)), want);
        }
    }
}
