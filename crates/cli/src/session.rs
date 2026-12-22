//! What the terminal commands and the agent tools have in common.
use isocratic_core::engine::Engine;
use serde_json::{json, Value};
use std::{fmt::Write, fs, path::Path};

#[derive(Default)]
pub struct Session {
    engine: Engine,
}

fn load(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn base64(s: &str) -> Option<Vec<u8>> {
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

/// The run without its points, which are long.
fn summary(run: &Value) -> Value {
    let mut r = run.clone();
    for s in r["signals"].as_array_mut().into_iter().flatten() {
        let v: Vec<f64> = s["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let (start, step) = (s["start_min"].as_f64().unwrap_or(0.0), s["step_min"].as_f64().unwrap_or(0.0));
        s["points"] = json!(v.len());
        s["end_min"] = json!(start + step * v.len().saturating_sub(1) as f64);
        s["lowest"] = json!(v.iter().cloned().fold(f64::MAX, f64::min));
        s["highest"] = json!(v.iter().cloned().fold(f64::MIN, f64::max));
        s.as_object_mut().map(|o| o.remove("values"));
    }
    r
}

impl Session {
    fn raw(&mut self, file: &str) -> Result<Value, String> {
        let mut paths = vec![Path::new(file).to_path_buf()];
        // A ChemStation run is a folder with one file per detector signal.
        if paths[0].is_dir() {
            paths = fs::read_dir(&paths[0]).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ch"))).collect();
            paths.sort();
        }
        let mut run = Value::Null;
        for path in paths {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            run = self.engine.call("open", json!({ "name": name, "join": run["id"] }), &load(&path)?).map_err(|e| format!("{file}: {e}"))?;
        }
        if run.is_null() { Err(format!("{file}: no .ch trace inside")) } else { Ok(run) }
    }

    pub fn open(&mut self, file: &str) -> Result<Value, String> {
        self.raw(file).map(|r| summary(&r))
    }

    pub fn trace(&mut self, file: &str, signal: usize) -> Result<String, String> {
        let r = self.raw(file)?;
        let s = r["signals"].get(signal).ok_or_else(|| format!("{file} has no signal {signal}"))?;
        let (a, d) = (s["start_min"].as_f64().unwrap_or(0.0), s["step_min"].as_f64().unwrap_or(0.0));
        let mut t = format!("minutes,{}\n", s["units"].as_str().unwrap_or("signal"));
        for (i, v) in s["values"].as_array().into_iter().flatten().enumerate() {
            let _ = writeln!(t, "{:.6},{v}", a + d * i as f64);
        }
        Ok(t)
    }

    pub fn peaks(&mut self, file: &str, o: &Value) -> Result<Value, String> {
        let r = self.raw(file)?;
        let mut set = json!({ "from_min": o["from"], "to_min": o["to"], "min_height": o["min_height"] });
        if o["width"].is_number() {
            set["peak_width_min"] = o["width"].clone();
        }
        if o["overlap"].is_string() {
            set["overlap"] = o["overlap"].clone();
        }
        let signal = o["signal"].as_f64().unwrap_or(0.0) as usize;
        let mut v = self.engine.call("process", json!({ "method": { "integration": set }, "runs": [{ "id": r["id"], "signal": signal }] }), &[])?;
        Ok(v["runs"][0].take())
    }

    pub fn demo(&mut self) -> Result<Value, String> {
        let d = self.engine.call("demo", Value::Null, &[])?;
        let runs: Vec<Value> = d["runs"].as_array().into_iter().flatten().map(|r| json!({ "id": r["run"]["id"], "role": r["role"], "amount": r["amount"] })).collect();
        self.engine.call("process", json!({ "method": d["method"], "runs": runs }), &[])
    }

    /// Opens every file a project names and checks each against its stored fingerprint.
    fn gather(&mut self, p: &Value, home: &Path) -> Result<(Vec<Value>, Vec<String>), String> {
        let mut demo: Option<Value> = None;
        let (mut runs, mut changed) = (vec![], vec![]);
        for r in p["runs"].as_array().ok_or("the project lists no runs")? {
            let name = r["file"].as_str().ok_or("a run has no file name")?;
            let opened = if let Some(d) = r["data"].as_str() {
                self.engine.call("open", json!({ "name": name }), &base64(d).ok_or_else(|| format!("{name}: stored data is damaged"))?)?
            } else if let Some(i) = r["demo"].as_u64() {
                if demo.is_none() {
                    demo = Some(self.engine.call("demo", Value::Null, &[])?);
                }
                demo.as_ref().map(|d| d["runs"][i as usize]["run"].clone()).filter(|v| !v.is_null()).ok_or("no such demo run")?
            } else {
                self.raw(&home.join(r["path"].as_str().unwrap_or(name)).to_string_lossy())?
            };
            if r["sha256"].as_str().is_some_and(|h| opened["sha256"] != h) {
                changed.push(name.to_string());
            }
            for part in r["also"].as_array().into_iter().flatten() {
                let file = part["file"].as_str().unwrap_or("file");
                let bytes = part["data"].as_str().and_then(base64).ok_or_else(|| format!("{file}: stored data is damaged"))?;
                let run = self.engine.call("open", json!({ "name": file, "join": opened["id"] }), &bytes)?;
                if run["also"].as_array().and_then(|a| a.last()).is_none_or(|p| p["sha256"] != part["sha256"]) {
                    changed.push(file.to_string());
                }
            }
            let mut item = r.clone();
            item["id"] = opened["id"].clone();
            runs.push(item);
        }
        Ok((runs, changed))
    }

    pub fn process(&mut self, p: &Value, home: &Path) -> Result<Value, String> {
        let (runs, changed) = self.gather(p, home)?;
        if !changed.is_empty() {
            return Err(format!("these files changed since the project was saved: {}", changed.join(", ")));
        }
        self.engine.call("process", json!({ "method": p.get("method").cloned().unwrap_or(json!({})), "runs": runs }), &[])
    }

    fn project(file: &str) -> Result<Value, String> {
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

    pub fn compare(&mut self, dir: &str) -> Result<Value, String> {
        let theirs = if Path::new(dir).is_dir() {
            self.engine.call("report", Value::Null, &load(&Path::new(dir).join("Report.TXT"))?)?[0]["peaks"].clone()
        } else {
            self.open(dir)?["vendor"].clone()
        };
        let theirs = theirs.as_array().filter(|p| !p.is_empty()).ok_or("the instrument software left no peak table here")?;
        let ours = self.peaks(dir, &json!({}))?;
        let list = ours["peaks"].as_array().cloned().unwrap_or_default();
        let time = |p: &Value| p["retention_min"].as_f64().unwrap_or(f64::MAX);
        let rows: Vec<Value> = theirs.iter().map(|v| {
            let near = list.iter().min_by(|a, b| (time(a) - time(v)).abs().total_cmp(&(time(b) - time(v)).abs())).filter(|p| (time(p) - time(v)).abs() < 0.05);
            let off = |k: &str| near.and_then(|p| Some((p[k].as_f64()? / v[k].as_f64()? - 1.0) * 100.0));
            json!({ "retention_min": time(v), "vendor_area": v["area"], "our_area": near.map(|p| &p["area"]), "area_difference_percent": off("area"), "height_difference_percent": off("height"), "warnings": near.map(|p| &p["warnings"]) })
        }).collect();
        Ok(json!({ "vendor_peaks": rows.len(), "our_peaks": list.len(), "rows": rows }))
    }
}

/// Readable text for the terminal: lists of alike objects become tables.
pub fn plain(v: &Value) -> String {
    let mut out = String::new();
    write_plain(v, 0, &mut out);
    out
}

fn cell(v: &Value) -> String {
    match v {
        Value::Null => "".into(),
        Value::String(s) => s.clone(),
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.abs() >= 1000.0 { format!("{f:.0}") } else { format!("{f:.3}") }
        }
        Value::Array(a) => a.iter().map(cell).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    }
}

fn write_plain(v: &Value, pad: usize, out: &mut String) {
    let gap = " ".repeat(pad);
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                let nested = x.is_object() || x.as_array().is_some_and(|a| a.first().is_some_and(Value::is_object));
                if nested {
                    let _ = writeln!(out, "{gap}{k}");
                    write_plain(x, pad + 2, out);
                } else {
                    let _ = writeln!(out, "{gap}{k}: {}", cell(x));
                }
            }
        }
        Value::Array(a) => {
            let flat = a.iter().all(|x| x.as_object().is_some_and(|o| o.values().all(|y| !y.is_object() && !y.as_array().is_some_and(|b| b.first().is_some_and(Value::is_object)))));
            let Some(first) = a.first().and_then(Value::as_object).filter(|_| flat) else {
                for x in a {
                    write_plain(x, pad, out);
                    out.push('\n');
                }
                return;
            };
            let keys: Vec<&String> = first.keys().collect();
            let rows: Vec<Vec<String>> = a.iter().map(|x| keys.iter().map(|k| cell(&x[k.as_str()])).collect()).collect();
            let wide: Vec<usize> = keys.iter().enumerate().map(|(i, k)| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0).max(k.len())).collect();
            let line = |c: Vec<String>| c.iter().zip(&wide).map(|(s, w)| format!("{s:>w$}")).collect::<Vec<_>>().join("  ");
            let _ = writeln!(out, "{gap}{}", line(keys.iter().map(|k| k.to_string()).collect()).trim_end());
            for r in rows {
                let _ = writeln!(out, "{gap}{}", line(r).trim_end());
            }
        }
        x => {
            let _ = writeln!(out, "{gap}{}", cell(x));
        }
    }
}
