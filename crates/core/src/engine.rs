//! One entry point for the app, the command line and agents.
use crate::{calibrate::*, demo, integrate::*, io, model::*};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, collections::HashMap};

#[derive(Default)]
pub struct Engine {
    runs: HashMap<u32, Run>,
    next: u32,
    /// Peaks found last time for each run and signal, with the settings used. A hand edit in one
    /// run then costs nothing in the others.
    found: RefCell<HashMap<(u32, usize), (String, Vec<Peak>)>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Method {
    pub integration: Settings,
    pub compounds: Vec<Compound>,
    pub calibration: Calibration,
    pub void_min: Option<f64>,
    pub limits: Limits,
}

impl Default for Method {
    fn default() -> Self {
        Method { integration: Settings::default(), compounds: vec![], calibration: Calibration::default(), void_min: None, limits: Limits::default() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Compound {
    pub name: String,
    pub retention_min: f64,
    #[serde(default = "window")]
    pub window_min: f64,
}
fn window() -> f64 {
    0.15
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Calibration {
    pub curve: Curve,
    pub weight: Weight,
    /// Uses height in place of area.
    pub height: bool,
    pub unit: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    pub min_resolution: Option<f64>,
    pub max_tailing: Option<f64>,
    pub min_plates: Option<f64>,
    pub min_signal_to_noise: Option<f64>,
    pub min_r2: Option<f64>,
    /// Largest allowed difference for standards and checks, in percent.
    pub max_error_percent: Option<f64>,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { min_resolution: Some(1.5), max_tailing: Some(2.0), min_plates: Some(2000.0), min_signal_to_noise: Some(10.0), min_r2: Some(0.995), max_error_percent: Some(15.0) }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Item {
    pub id: u32,
    #[serde(default)]
    pub signal: usize,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub amount: Option<f64>,
    #[serde(default)]
    pub edits: Vec<Edit>,
    /// Compounds left out of the calibration for this run.
    #[serde(default)]
    pub skip: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Batch {
    #[serde(default)]
    pub method: Method,
    pub runs: Vec<Item>,
}

fn hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|v| format!("{v:02x}")).collect()
}

impl Engine {
    /// Runs one operation. `data` carries file bytes for `open`.
    pub fn call(&mut self, op: &str, params: Value, data: &[u8]) -> Result<Value, String> {
        fn read<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, String> {
            serde_json::from_value(v).map_err(|e| e.to_string())
        }
        match op {
            "version" => Ok(json!({ "version": crate::VERSION })),
            "open" => {
                let id = self.open(params["name"].as_str().unwrap_or("file"), data)?;
                match params["join"].as_u64() {
                    Some(to) => self.join(to as u32, id),
                    None => Ok(json!(self.runs[&id])),
                }
            }
            "demo" => Ok(self.demo()),
            "close" => {
                let id = params["id"].as_u64().map_or(u32::MAX, |i| i as u32);
                self.found.get_mut().retain(|k, _| k.0 != id);
                Ok(json!({ "closed": self.runs.remove(&id).is_some() }))
            }
            "process" => self.process(&read(params)?),
            "report" => Ok(json!(io::chemstation_report::read_report(data))),
            "record" => record(params),
            "seal" => Ok(json!({ "contents": contents(params) })),
            "verify" => verify(params),
            _ => Err(format!("unknown operation {op}")),
        }
    }

    pub fn open(&mut self, name: &str, b: &[u8]) -> Result<u32, String> {
        let mut run = Run { id: 0, file: name.into(), sha256: hex(b), format: String::new(), sample: String::new(), acquired: String::new(), operator: String::new(), method: String::new(), signals: vec![], also: vec![], vendor: vec![] };
        if b.starts_with(b"CDF") || b.starts_with(b"\x89HDF") {
            let f = io::netcdf::read_cdf(b).map_err(|e| e.to_string())?;
            let get = |k: &str| f.text.get(k).cloned().unwrap_or_default();
            run.format = "AIA/ANDI".into();
            run.sample = get("sample_name");
            run.acquired = get("injection_date_time_stamp");
            run.operator = get("operator_name");
            run.method = get("detection_method_name");
            run.signals = vec![f.signal];
            run.vendor = f.vendor;
        } else if b.starts_with(b"\x03130") {
            let f = io::chemstation::read_ch(b).map_err(|e| e.to_string())?;
            run.format = "Agilent ChemStation".into();
            (run.sample, run.acquired, run.operator, run.method) = (f.sample, f.acquired, f.operator, f.method);
            run.signals = vec![f.signal];
        } else if b.iter().take(2000).filter(|c| **c == 0).count() > 0 && !b.starts_with(&[0xFF, 0xFE]) {
            return Err("This file type is not supported yet. Export the run as AIA/ANDI (.cdf) or CSV".into());
        } else {
            run.format = "Text table".into();
            run.signals = io::table::read_table(b).map_err(|e| e.to_string())?;
        }
        if run.sample.is_empty() {
            run.sample = name.rsplit_once('.').map_or(name, |n| n.0).into();
        }
        Ok(self.add(run))
    }

    /// Adds the signals of run `id` to run `to`, for detectors that save one file per wavelength.
    fn join(&mut self, to: u32, id: u32) -> Result<Value, String> {
        let part = self.runs.remove(&id).ok_or("no such run")?;
        let run = self.runs.get_mut(&to).ok_or("the run to add to is not open")?;
        run.also.push(Part { file: part.file, sha256: part.sha256 });
        run.signals.extend(part.signals);
        Ok(json!(run))
    }

    fn add(&mut self, mut run: Run) -> u32 {
        self.next += 1;
        run.id = self.next;
        self.runs.insert(run.id, run);
        self.next
    }

    fn demo(&mut self) -> Value {
        let runs: Vec<Value> = demo::runs()
            .iter()
            .map(|d| {
                let signal = d.signal();
                let bytes: Vec<u8> = signal.values.iter().flat_map(|v| v.to_le_bytes()).collect();
                let id = self.add(Run { id: 0, file: d.file.into(), sha256: hex(&bytes), format: "Synthetic demo".into(), sample: d.file[3..].into(), acquired: String::new(), operator: String::new(), method: "Demo".into(), signals: vec![signal], also: vec![], vendor: vec![] });
                json!({ "run": self.runs[&id], "role": d.role, "amount": d.amount })
            })
            .collect();
        let compounds: Vec<Value> = demo::COMPOUNDS.iter().map(|c| json!({ "name": c.0, "retention_min": c.1, "window_min": 0.15 })).collect();
        json!({ "runs": runs, "method": { "compounds": compounds, "void_min": 1.28, "calibration": { "unit": "mg/L" }, "integration": { "peak_width_min": 0.08, "from_min": 1.6 } } })
    }

    pub fn process(&self, batch: &Batch) -> Result<Value, String> {
        let m = &batch.method;
        if !(m.integration.peak_width_min > 0.0) {
            return Err("Peak width must be above zero".into());
        }
        let settings = serde_json::to_string(&m.integration).map_err(|e| e.to_string())?;
        let mut found: Vec<(&Item, Vec<Peak>, Vec<Option<usize>>)> = vec![];
        for item in &batch.runs {
            let run = self.runs.get(&item.id).ok_or_else(|| format!("run {} is not open", item.id))?;
            let sig = run.signals.get(item.signal).ok_or_else(|| format!("{} has no signal {}", run.file, item.signal))?;
            let mut memory = self.found.borrow_mut();
            let last = memory.entry((item.id, item.signal)).or_default();
            if last.0 != settings {
                *last = (settings.clone(), find(sig, &m.integration));
            }
            let peaks = complete(sig, &m.integration, last.1.clone(), &item.edits, m.void_min);
            // Each compound takes the nearest peak in its window. A peak is used once.
            let mut taken = vec![false; peaks.len()];
            let mut match_of = vec![None; m.compounds.len()];
            let mut pairs: Vec<(f64, usize, usize)> = vec![];
            for (c, q) in m.compounds.iter().enumerate() {
                for (k, p) in peaks.iter().enumerate() {
                    let d = (p.retention_min - q.retention_min).abs();
                    if d <= q.window_min {
                        pairs.push((d, c, k));
                    }
                }
            }
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, c, k) in pairs {
                if match_of[c].is_none() && !taken[k] {
                    match_of[c] = Some(k);
                    taken[k] = true;
                }
            }
            found.push((item, peaks, match_of));
        }

        let response = |p: &Peak| if m.calibration.height { p.height } else { p.area };
        let mut fits: Vec<Option<Fit>> = vec![];
        let mut curves = vec![];
        for (c, q) in m.compounds.iter().enumerate() {
            let mut used = vec![];
            let mut points = vec![];
            for (item, peaks, match_of) in &found {
                if let ("standard", Some(x), Some(k)) = (item.role.as_str(), item.amount, match_of[c]) {
                    let skip = item.skip.contains(&q.name);
                    points.push((item.id, x, response(&peaks[k]), skip));
                    if !skip {
                        used.push((x, response(&peaks[k])));
                    }
                }
            }
            let result = fit(&used, m.calibration.curve, m.calibration.weight);
            let f = result.as_ref().ok();
            let rows: Vec<Value> = points
                .iter()
                .map(|&(id, x, y, skip)| {
                    let back = f.and_then(|f| f.amount(y));
                    json!({ "run": id, "amount": x, "response": y, "skipped": skip, "back": back, "error_percent": back.filter(|_| x > 0.0).map(|b| (b / x - 1.0) * 100.0) })
                })
                .collect();
            curves.push(json!({ "compound": q.name, "fit": f, "problem": result.as_ref().err(), "points": rows }));
            fits.push(result.ok());
        }

        let mut runs = vec![];
        let (mut passed, mut failed) = (0, 0);
        for (item, peaks, match_of) in &found {
            let mut amounts = vec![];
            let mut checks = vec![];
            let mut check = |compound: &str, what: &str, value: Option<f64>, limit: Option<f64>, least: bool| {
                if let (Some(v), Some(l)) = (value, limit) {
                    let ok = if least { v >= l } else { v.abs() <= l };
                    if ok { passed += 1 } else { failed += 1 }
                    checks.push(json!({ "compound": compound, "check": what, "value": v, "limit": l, "at_least": least, "pass": ok }));
                }
            };
            for (c, q) in m.compounds.iter().enumerate() {
                let Some(k) = match_of[c] else {
                    amounts.push(json!({ "compound": q.name, "peak": null, "amount": null, "note": "not found" }));
                    // A compound that no standard contains is not expected in the checks either.
                    let expected = found.iter().any(|(i, _, m)| i.role == "standard" && m[c].is_some());
                    if expected && matches!(item.role.as_str(), "standard" | "check") {
                        check(&q.name, "Found", Some(0.0), Some(1.0), true);
                    }
                    continue;
                };
                let p = &peaks[k];
                let value = fits[c].as_ref().and_then(|f| f.amount(response(p)));
                let note = fits[c].as_ref().zip(value).and_then(|(f, v)| {
                    if f.lod.is_some_and(|l| v < l) {
                        Some("below detection limit")
                    } else if v < f.low * 0.999 && item.role != "standard" {
                        Some("below lowest standard")
                    } else if v > f.high * 1.001 && item.role != "standard" {
                        Some("above highest standard")
                    } else {
                        None
                    }
                });
                let nominal = item.amount.filter(|a| *a > 0.0);
                let error = value.zip(nominal).map(|(v, n)| (v / n - 1.0) * 100.0);
                amounts.push(json!({ "compound": q.name, "peak": k, "amount": value, "note": note, "error_percent": error }));
                if matches!(item.role.as_str(), "standard" | "check") {
                    let l = &m.limits;
                    check(&q.name, "Resolution", p.resolution, l.min_resolution, true);
                    check(&q.name, "Tailing", p.tailing, l.max_tailing, false);
                    check(&q.name, "Plates", p.plates, l.min_plates, true);
                    check(&q.name, "Signal to noise", p.signal_to_noise, l.min_signal_to_noise, true);
                    if !item.skip.contains(&q.name) {
                        check(&q.name, "Error %", error, l.max_error_percent, false);
                    }
                }
            }
            let run = &self.runs[&item.id];
            runs.push(json!({ "id": item.id, "file": run.file, "sha256": run.sha256, "noise": noise(&run.signals[item.signal].values), "peaks": peaks, "amounts": amounts, "checks": checks }));
        }
        for (c, f) in fits.iter().enumerate() {
            if let (Some(f), Some(l)) = (f, m.limits.min_r2) {
                let ok = f.r2 >= l;
                if ok { passed += 1 } else { failed += 1 }
                curves[c]["pass"] = json!(ok);
            }
        }
        // Responses at two wavelengths cannot share a calibration curve.
        let trace = |i: &Item| self.runs[&i.id].signals[i.signal].name.as_str();
        let mut problems = vec![];
        if let Some(first) = found.iter().find(|(i, _, m)| i.role == "standard" && m.iter().any(Option::is_some)).map(|(i, ..)| trace(i)) {
            for (item, ..) in found.iter().filter(|(i, ..)| i.role != "blank" && trace(i) != first) {
                failed += 1;
                problems.push(json!({ "run": item.id, "problem": format!("measured on {}, while the first standard was measured on {first}", trace(item)) }));
            }
        }
        Ok(json!({ "engine": crate::VERSION, "runs": runs, "curves": curves, "problems": problems, "passed": passed, "failed": failed }))
    }
}

/// Adds an entry to the audit trail. Each hash covers the entry and the hash before it.
fn record(p: Value) -> Result<Value, String> {
    let before = p["previous"].as_str().unwrap_or("").to_string();
    let entry = p.get("entry").cloned().ok_or("nothing to record")?;
    let hash = hex(format!("{before}\n{entry}").as_bytes());
    Ok(json!({ "previous": before, "entry": entry, "hash": hash }))
}

/// One hash over everything in a project that can change a result: the method, and each run's role,
/// amount, hand edits and file fingerprint. The files themselves are covered by their fingerprints.
fn contents(mut p: Value) -> String {
    let mut runs = p["runs"].take();
    for r in runs.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        r.remove("data");
        for part in r.get_mut("also").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            part.remove("data");
        }
    }
    hex(json!({ "method": p["method"].take(), "runs": runs }).to_string().as_bytes())
}

/// Checks a trail, and the project around it when that is given too. A chain cannot show that its
/// own end is missing, so a project must end with the save that sealed what is in it.
fn verify(mut p: Value) -> Result<Value, String> {
    let trail = p["trail"].take();
    let trail = trail.as_array().map_or(&[][..], Vec::as_slice);
    let bad = |problem: String, at: Option<usize>| Ok(json!({ "intact": false, "problem": problem, "first_problem": at }));
    let mut before = "";
    for (i, e) in trail.iter().enumerate() {
        let hash = e["hash"].as_str().unwrap_or("");
        if e["previous"].as_str() != Some(before) || hash != hex(format!("{before}\n{}", e["entry"]).as_bytes()) {
            return bad(format!("the audit trail was altered at entry {}", i + 1), Some(i));
        }
        before = hash;
    }
    if p.get("runs").is_some() {
        let Some(last) = trail.last() else {
            return bad("it has no audit trail, so nothing shows whether it was changed".into(), None);
        };
        let Some(sealed) = last["entry"]["contents"].as_str() else {
            return bad("the audit trail does not end with a save, so entries may be missing".into(), None);
        };
        if sealed != contents(p) {
            return bad("the method, amounts, hand edits or fingerprints were changed outside Isocratic, or the end of the audit trail is missing".into(), None);
        }
    }
    Ok(json!({ "intact": true, "last": before }))
}
