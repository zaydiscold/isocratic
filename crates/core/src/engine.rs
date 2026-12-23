//! One entry point for the app, the command line and agents.
use crate::{calibrate::*, demo, identify::*, integrate::*, io, model::*};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, collections::{BTreeMap, HashMap}, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

#[derive(Default)]
pub struct Engine {
    runs: HashMap<u32, Run>,
    next: u32,
    /// Peaks found last time for each run and signal, with the settings used. A hand edit in one
    /// run then costs nothing in the others.
    found: RefCell<HashMap<(u32, usize), (String, Found)>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Method {
    pub integration: Settings,
    pub compounds: Vec<Compound>,
    /// Keeps every window where the method puts it, also in a run that came early or late.
    pub fixed_windows: bool,
    pub calibration: Calibration,
    pub void_min: Option<f64>,
    pub limits: Limits,
}

impl Default for Method {
    fn default() -> Self {
        Method { integration: Settings::default(), compounds: vec![], fixed_windows: false, calibration: Calibration::default(), void_min: None, limits: Limits::default() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
pub struct Calibration {
    pub curve: Curve,
    pub weight: Weight,
    /// Uses height in place of area.
    pub height: bool,
    pub unit: String,
    /// The compound added to every run in a known amount. Responses are then ratios to its own.
    pub internal: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub min_resolution: Option<f64>,
    pub min_tailing: Option<f64>,
    pub max_tailing: Option<f64>,
    pub min_plates: Option<f64>,
    pub min_signal_to_noise: Option<f64>,
    pub min_r2: Option<f64>,
    /// Largest allowed difference for standards and checks, in percent.
    pub max_error_percent: Option<f64>,
    /// Largest allowed spread between repeats, in percent of their mean.
    pub max_rsd_percent: Option<f64>,
}

impl Default for Limits {
    fn default() -> Self {
        // Tailing: USP <621> and Ph. Eur. 2.2.46 allow a symmetry factor of 0.8 to 1.8.
        Limits { min_resolution: Some(1.5), min_tailing: Some(0.8), max_tailing: Some(1.8), min_plates: Some(2000.0), min_signal_to_noise: Some(10.0), min_r2: Some(0.995), max_error_percent: Some(15.0), max_rsd_percent: None }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Item {
    pub id: u32,
    /// Number, from 0, or name.
    #[serde(default)]
    pub signal: Value,
    /// "standard", "check", "blank" or "unknown".
    #[serde(default)]
    pub role: String,
    /// What a standard or check holds of every compound that `amounts` does not name.
    #[serde(default)]
    pub amount: Option<f64>,
    #[serde(default)]
    pub amounts: BTreeMap<String, f64>,
    /// What to call the sample, when the name in the file will not do.
    #[serde(default)]
    pub sample: Option<String>,
    /// Times the sample was diluted. Its amounts are multiplied by it.
    #[serde(default)]
    pub dilution: Option<f64>,
    #[serde(default)]
    pub edits: Vec<Edit>,
    /// Compounds left out of the calibration for this run.
    #[serde(default)]
    pub skip: Vec<String>,
}

/// Everything a run in a project may say. The rest is a slip of the pen, and is refused.
const RUN_FIELDS: [&str; 21] = ["id", "sample", "time_unit", "signal", "role", "amount", "amounts", "dilution", "edits", "skip", "file", "path", "sha256", "data", "also", "kept", "vendor", "demo", "injection", "beside", "data_from"];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    #[serde(default)]
    pub method: Method,
    pub runs: Vec<Item>,
}

/// What to do instead, for files that are not text and that no reader here understands.
fn unreadable(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x11, 0x47, 0x11, 0x47]) {
        return Some("This is a result of UNICORN 3 to 5 (.res), which this version does not read. In UNICORN, export its curves as text and open that");
    }
    if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) || !b.iter().take(2000).any(|c| *c == 0) {
        return None;
    }
    Some("This file type is not supported yet. Export the run as AIA/ANDI (.cdf) or CSV")
}

/// The injections in an archive that can hold a sequence, or null for a file that is one run.
fn inside(b: &[u8]) -> Result<Value, String> {
    if !b.starts_with(b"PK\x03\x04") {
        return Ok(Value::Null);
    }
    let z = io::zip::Zip::read(b).map_err(|e| e.to_string())?;
    Ok(match sequence(&z)? {
        Some(list) => list.iter().enumerate().map(|(i, s)| json!({ "number": i + 1, "name": s.0, "empty": s.1 })).collect(),
        None => Value::Null,
    })
}

/// Name of every injection, and whether it holds no signal.
fn sequence(z: &io::zip::Zip) -> Result<Option<Vec<(String, bool)>>, String> {
    if io::chromeleon::is_archive(z) {
        return io::chromeleon::injections(z).map(|l| Some(l.into_iter().map(|i| { let empty = i.empty(); (i.name, empty) }).collect())).map_err(|e| e.to_string());
    }
    let runs = io::openlab::runs(z);
    Ok((!runs.is_empty()).then(|| runs.iter().map(|p| (p.base()[..p.base().len() - 3].to_string(), false)).collect()))
}

/// Reads one run out of a zip: the run itself, or the injection asked for.
fn unzip(b: &[u8], which: &Value) -> Result<(io::Read, Option<usize>), String> {
    let z = io::zip::Zip::read(b).map_err(|e| e.to_string())?;
    if io::unicorn::is_result(&z) {
        return io::unicorn::read_zip(&z).map(|r| (r, None)).map_err(|e| e.to_string());
    }
    let Some(list) = sequence(&z)? else { return io::openlab::read_dx(&z).map(|r| (r, None)).map_err(|e| e.to_string()) };
    let full: Vec<usize> = (0..list.len()).filter(|i| !list[*i].1).collect();
    let k = match which {
        Value::Null if full.len() == 1 => Some(full[0]),
        Value::String(s) => list.iter().position(|l| l.0 == *s).or_else(|| s.trim().parse::<usize>().ok()?.checked_sub(1)),
        v => v.as_u64().and_then(|v| (v as usize).checked_sub(1)),
    }.filter(|k| *k < list.len());
    let Some(k) = k else {
        let names: Vec<String> = full.iter().take(30).map(|i| format!("{} ({})", i + 1, list[*i].0)).collect();
        let rest = full.len().saturating_sub(30);
        return Err(format!("this file holds {} injections. Choose one by its number or name: {}{}", full.len(), names.join(", "), if rest > 0 { format!(" and {rest} more") } else { String::new() }));
    };
    if list[k].1 {
        return Err(format!("injection {} ({}) holds no signal. It may never have run", k + 1, list[k].0));
    }
    if io::chromeleon::is_archive(&z) {
        let all = io::chromeleon::injections(&z).map_err(|e| e.to_string())?;
        return io::chromeleon::read(&z, &all[k]).map(|r| (r, Some(k + 1))).map_err(|e| e.to_string());
    }
    let run = io::openlab::runs(&z)[k].unpack(&mut (256 << 20)).map_err(|e| e.to_string())?;
    io::zip::Zip::read(&run).and_then(|z| io::openlab::read_dx(&z)).map(|r| (r, Some(k + 1))).map_err(|e| format!("injection {} ({}): {e}", k + 1, list[k].0))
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
            "defaults" => Ok(json!(Method::default())),
            "open" => {
                let beside: Vec<String> = params.get("beside").filter(|v| !v.is_null()).map(|v| read(v.clone())).transpose()?.unwrap_or_default();
                let id = self.open_one(params["name"].as_str().unwrap_or("file"), data, params["time_unit"].as_str(), &params["injection"])?;
                let run = self.runs.get_mut(&id).ok_or("no such run")?;
                let (files, note) = io::chemstation::unread(&beside);
                run.beside = files;
                run.notes.extend(note);
                match params["join"].as_u64() {
                    Some(to) => self.join(to as u32, id),
                    None => Ok(json!(self.runs[&id])),
                }
            }
            "inside" => inside(data).map(|l| json!({ "injections": l })),
            "demo" => Ok(self.demo()),
            "close" => {
                let id = params["id"].as_u64().map_or(u32::MAX, |i| i as u32);
                self.found.get_mut().retain(|k, _| k.0 != id);
                Ok(json!({ "closed": self.runs.remove(&id).is_some() }))
            }
            "compare" => {
                let id = params["run"].as_u64().map_or(0, |i| i as u32);
                self.compare(id, params.get("integration").cloned().unwrap_or(json!({})))
            }
            "process" => {
                for (i, run) in params["runs"].as_array().into_iter().flatten().enumerate() {
                    if let Some(k) = run.as_object().and_then(|o| o.keys().find(|k| !RUN_FIELDS.contains(&k.as_str()))) {
                        return Err(format!("run {}: there is no setting called \"{k}\"", i + 1));
                    }
                }
                self.process(&read(params)?)
            }
            "report" => {
                let id = params["run"].as_u64().map_or(0, |i| i as u32);
                // A project keeps the tables themselves, one per signal.
                let Some(kept) = params.get("vendor").filter(|v| !v.is_null()) else { return self.report(id, data) };
                let kept: Vec<Vec<VendorPeak>> = read(kept.clone())?;
                let run = self.runs.get_mut(&id).ok_or("no such run")?;
                if kept.len() != run.signals.len() {
                    return Err(format!("{} has {} signals, but the project holds peak tables for {}", run.file, run.signals.len(), kept.len()));
                }
                for (s, peaks) in run.signals.iter_mut().zip(kept) {
                    s.vendor = peaks;
                }
                Ok(json!({ "vendor": run.signals.iter().map(|s| &s.vendor).collect::<Vec<_>>(), "without_trace": [] }))
            }
            "record" => record(params),
            "seal" => Ok(json!({ "contents": contents(params) })),
            "verify" => verify(params),
            // Parts with their own file answer to their own operations.
            _ => [crate::spectra::call, crate::together::call, crate::steady::call, crate::export::call]
                .iter()
                .find_map(|part| part(self, op, &params, data))
                .unwrap_or_else(|| Err(format!("unknown operation {op}"))),
        }
    }

    pub(crate) fn run(&self, id: &Value) -> Result<&Run, String> {
        id.as_u64().and_then(|i| self.runs.get(&(i as u32))).ok_or_else(|| "no such run".into())
    }

    pub(crate) fn run_mut(&mut self, id: &Value) -> Result<&mut Run, String> {
        id.as_u64().and_then(|i| self.runs.get_mut(&(i as u32))).ok_or_else(|| "no such run".into())
    }

    /// Reads one file. `time_unit` settles minutes or seconds for a text file that does not say.
    pub fn open(&mut self, name: &str, b: &[u8], time_unit: Option<&str>) -> Result<u32, String> {
        self.open_one(name, b, time_unit, &Value::Null)
    }

    /// The same, for a file that can hold a whole sequence. `injection` chooses by number or name.
    fn open_one(&mut self, name: &str, b: &[u8], time_unit: Option<&str>, injection: &Value) -> Result<u32, String> {
        if let Some(u) = time_unit.filter(|u| io::table::per_minute(u).is_none()) {
            return Err(format!("{name}: a time unit is minutes or seconds, not \"{u}\""));
        }
        let mut run = Run { file: name.into(), sha256: hex(b), ..Run::default() };
        if b.starts_with(b"CDF") || b.starts_with(b"\x89HDF") {
            let f = io::netcdf::read_cdf(b).map_err(|e| e.to_string())?;
            let get = |k: &str| f.text.get(k).cloned().unwrap_or_default();
            run.format = "AIA/ANDI".into();
            run.sample = get("sample_name");
            run.acquired = get("injection_date_time_stamp");
            run.operator = get("operator_name");
            run.method = get("detection_method_name");
            // Clarity calls every run a control, so that word says nothing here.
            run.hints.role = io::table::role(&get("sample_type")).filter(|r| r != "check");
            run.signals = vec![f.signal];
        } else if io::chemstation::version(b).is_some() {
            let f = io::chemstation::read_ch(b).map_err(|e| e.to_string())?;
            run.format = "Agilent ChemStation".into();
            (run.sample, run.acquired, run.operator, run.method, run.signals) = (f.sample, f.acquired, f.operator, f.method, vec![f.signal]);
        } else if b.starts_with(b"PK\x03\x04") {
            let (read, chosen) = unzip(b, injection)?;
            run.take(read);
            run.injection = chosen;
        } else if io::ole::Ole::is(b) {
            run.take(io::shimadzu::read(b).map_err(|e| e.to_string())?);
        } else if let Some(what) = unreadable(b) {
            return Err(what.into());
        } else {
            run.take(io::table::read_table(b, time_unit).map_err(|e| e.to_string())?);
        }
        if run.injection.is_none() && !injection.is_null() {
            return Err(format!("{name} holds one run, so there is no injection {injection} to choose"));
        }
        if run.sample.is_empty() {
            run.sample = name.rsplit_once('.').map_or(name, |n| n.0).into();
        }
        for s in &run.signals {
            let missing: f64 = s.gaps.iter().map(|g| g[1] - g[0]).sum();
            if let Some(g) = s.gaps.iter().max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0]))) {
                let where_ = if s.gaps.len() == 1 { format!("from {:.3} to {:.3} {}", g[0], g[1], s.along()) } else { format!("in {} places, {missing:.3} {} together, the longest from {:.3} to {:.3} {}", s.gaps.len(), s.along(), g[0], g[1], s.along()) };
                run.notes.push(format!("{}: points are missing {where_}. A straight line stands in for them.", s.name));
            }
        }
        Ok(self.add(run))
    }

    /// Adds the signals of run `id` to run `to`, for detectors that save one file per wavelength.
    fn join(&mut self, to: u32, id: u32) -> Result<Value, String> {
        let part = self.runs.remove(&id).ok_or("no such run")?;
        let run = self.runs.get_mut(&to).ok_or("the run to add to is not open")?;
        run.also.push(Part { file: part.file, sha256: part.sha256 });
        run.signals.extend(part.signals);
        run.notes.extend(part.notes);
        Ok(json!(run))
    }

    /// Puts the peak tables of a report beside the signals they belong to.
    fn report(&mut self, id: u32, b: &[u8]) -> Result<Value, String> {
        let run = self.runs.get_mut(&id).ok_or("no such run")?;
        let mut tables: Vec<VendorSignal> = io::chemstation_report::read(b).into_iter().filter(|t| !t.peaks.is_empty()).collect();
        let (alone, mut without) = (tables.len() == 1 && run.signals.len() == 1, vec![]);
        for t in tables.drain(..) {
            match run.signals.iter_mut().find(|s| alone || io::chemstation_report::same_signal(&s.name, &t.description)) {
                Some(s) => s.vendor = t.peaks,
                None => without.push(t.description),
            }
        }
        Ok(json!({ "vendor": run.signals.iter().map(|s| &s.vendor).collect::<Vec<_>>(), "without_trace": without }))
    }

    /// Our peaks beside the instrument software's, for every signal that has both.
    fn compare(&self, id: u32, settings: Value) -> Result<Value, String> {
        let run = self.runs.get(&id).ok_or("no such run")?;
        let mut signals = vec![];
        for (i, s) in run.signals.iter().enumerate().filter(|(_, s)| !s.vendor.is_empty()) {
            let batch: Batch = serde_json::from_value(json!({ "method": { "integration": settings }, "runs": [{ "id": id, "signal": i }] })).map_err(|e| e.to_string())?;
            let ours: Vec<Peak> = serde_json::from_value(self.process(&batch)?["runs"][0]["peaks"].take()).map_err(|e| e.to_string())?;
            let total: f64 = s.vendor.iter().map(|v| v.area.abs()).sum();
            let rows: Vec<Value> = s.vendor.iter().map(|v| {
                let near = |x: f64| (x - v.retention_min).abs();
                // Ours, unless another of theirs lies closer to it.
                let p = ours.iter().min_by(|a, b| near(a.retention_min).total_cmp(&near(b.retention_min)))
                    .filter(|p| near(p.retention_min) <= p.width_half_min.unwrap_or(0.05).max(0.02) && s.vendor.iter().all(|o| (o.retention_min - p.retention_min).abs() >= near(p.retention_min)));
                let same = v.baseline.and_then(|b| area_above(s, b));
                let off = |a: Option<f64>, b: f64| a.filter(|_| b != 0.0).map(|a| (a / b - 1.0) * 100.0);
                json!({
                    "retention_min": v.retention_min, "their_area": v.area, "our_area": p.map(|p| p.area), "area_difference_percent": off(p.map(|p| p.area), v.area),
                    "on_their_baseline_percent": off(same, v.area), "height_difference_percent": off(p.map(|p| p.height), v.height),
                    "area_share_percent": 100.0 * v.area.abs() / total, "warnings": p.map(|p| &p.warnings),
                })
            }).collect();
            signals.push(json!({ "signal": s.name, "their_peaks": s.vendor.len(), "our_peaks": ours.len(), "rows": rows }));
        }
        if signals.is_empty() {
            return Err(format!("{}: the instrument software left no peak table with this run", run.file));
        }
        Ok(json!({ "file": run.file, "signals": signals }))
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
                let id = self.add(Run { file: d.file.into(), sha256: hex(&bytes), format: "Synthetic demo".into(), sample: d.file[3..].into(), method: "Demo".into(), signals: vec![signal], ..Run::default() });
                json!({ "run": self.runs[&id], "role": d.role, "amount": d.amount })
            })
            .collect();
        let compounds: Vec<Value> = demo::COMPOUNDS.iter().map(|c| json!({ "name": c.0, "retention_min": c.1, "window_min": 0.15 })).collect();
        json!({ "runs": runs, "method": { "compounds": compounds, "void_min": 1.28, "calibration": { "unit": "mg/L" }, "integration": { "from_min": 1.6 } } })
    }

    /// The number of a signal in an open run, asked for by number or by name.
    pub fn which(&self, id: u32, signal: &Value) -> Result<usize, String> {
        Self::signal(self.runs.get(&id).ok_or("no such run")?, signal)
    }

    /// What a signal of an open run is measured along, when that is not minutes.
    pub fn axis(&self, id: u32, signal: &Value) -> Option<String> {
        self.which(id, signal).ok().and_then(|i| self.runs[&id].signals[i].axis.clone())
    }

    /// The signal a run asks for by number or by name. The first one when it does not say.
    fn signal(run: &Run, which: &Value) -> Result<usize, String> {
        let number = match which {
            Value::Null => Some(0),
            Value::String(s) => run.signals.iter().position(|x| x.name == *s).or_else(|| s.trim().parse().ok()),
            v => v.as_f64().filter(|v| *v >= 0.0 && v.fract() == 0.0).map(|v| v as usize),
        };
        number.filter(|i| *i < run.signals.len()).ok_or_else(|| {
            let names: Vec<String> = run.signals.iter().enumerate().map(|(i, s)| format!("{i} ({})", s.name)).collect();
            format!("{} has no signal {which}. It has {}", run.file, names.join(", "))
        })
    }

    pub fn process(&self, batch: &Batch) -> Result<Value, String> {
        let m = &batch.method;
        sensible(m)?;
        let mut rows = vec![];
        for item in &batch.runs {
            let run = self.runs.get(&item.id).ok_or_else(|| format!("run {} is not open", item.id))?;
            let role = match item.role.as_str() {
                "" | "sample" => "unknown",
                r @ ("unknown" | "standard" | "check" | "blank") => r,
                r => return Err(format!("{}: there is no role \"{r}\". Use standard, check, blank or unknown", run.file)),
            };
            if item.amount.iter().chain(item.amounts.values()).any(|a| !(*a >= 0.0)) {
                return Err(format!("{}: an amount cannot be below zero", run.file));
            }
            if item.dilution.is_some_and(|d| !(d > 0.0)) {
                return Err(format!("{}: the dilution must be above zero", run.file));
            }
            rows.push(Row { item, run, role, signal: Self::signal(run, &item.signal)?, peaks: vec![], matches: Matches::default(), notes: vec![] });
        }
        // Every run in a sequence is treated alike, so a width that is not set is measured once: the
        // middle one of the standards, or of all runs when there are none.
        let mut set = m.integration.clone();
        // A method is about minutes or about millilitres. What a run says along the other one, its times
        // and widths cannot be applied to.
        let lead = rows.iter().find(|r| r.role == "standard").or(rows.first()).map(|r| &r.run.signals[r.signal]);
        let axis = lead.and_then(|s| s.axis.clone());
        let along = lead.map_or("min", |s| s.along()).to_string();
        let same = |r: &Row| r.run.signals[r.signal].axis == axis;
        if set.peak_width_min.is_none() || set.widening.is_none() {
            let some = |only: bool| -> Vec<Widths> {
                let traces: Vec<&Signal> = rows.iter().filter(|r| same(r) && (!only || r.role == "standard")).map(|r| &r.run.signals[r.signal]).collect();
                side_by_side(&traces, |s| widths_for(s, &set))
            };
            let mut widths = some(true);
            if widths.is_empty() {
                widths = some(false);
            }
            widths.sort_by(|a, b| a.narrowest.total_cmp(&b.narrowest).then(a.widening.total_cmp(&b.widening)));
            if let Some(w) = widths.get(widths.len() / 2) {
                (set.peak_width_min, set.widening) = (Some(w.narrowest), Some(w.widening));
            }
        }
        let own = Settings { overlap: set.overlap, ..Settings::default() };
        let settings = |s: &Settings| serde_json::to_string(s).map_err(|e| e.to_string());
        let (ours, others) = (settings(&set)?, settings(&own)?);
        // The search is the slow part. A run searched before with the same settings is not searched again.
        let (mut memory, open) = (self.found.borrow_mut(), &self.runs);
        let mut missing: Vec<(u32, usize, bool)> = rows.iter().map(|r| (r.item.id, r.signal, same(r))).filter(|k| memory.get(&(k.0, k.1)).is_none_or(|m| m.0 != *if k.2 { &ours } else { &others })).collect();
        missing.sort_unstable();
        missing.dedup();
        for (key, found) in missing.iter().zip(side_by_side(&missing, |(id, s, same)| find(&open[id].signals[*s], if *same { &set } else { &own }))) {
            memory.insert((key.0, key.1), (if key.2 { ours.clone() } else { others.clone() }, found));
        }
        for r in &mut rows {
            let sig = &r.run.signals[r.signal];
            let last = &memory[&(r.item.id, r.signal)];
            let same = sig.axis == axis;
            let Found { peaks, notes, .. } = complete(sig, if same { &set } else { &own }, last.1.clone(), &r.item.edits, m.void_min.filter(|_| same));
            r.matches = if same { identify(&m.compounds, &peaks, m.fixed_windows) } else { Matches { peaks: vec![None; m.compounds.len()], at: vec![0.0; m.compounds.len()], follows: false } };
            (r.peaks, r.notes) = (peaks, notes);
            r.notes.extend(r.matches.moved(&m.compounds, &along));
        }

        let internal = m.calibration.internal.as_ref().and_then(|n| m.compounds.iter().position(|c| c.name == *n));
        let plain = |r: &Row, c: usize| r.matches.peaks[c].map(|k| if m.calibration.height { r.peaks[k].height } else { r.peaks[k].area });
        let given = |r: &Row, c: usize| r.item.amounts.get(&m.compounds[c].name).copied().or(r.item.amount);
        let response = |r: &Row, c: usize| match internal {
            Some(i) if i != c => {
                let beside = plain(r, i).filter(|v| *v > 0.0)?;
                Some(plain(r, c)? / beside * r.item.amounts.get(&m.compounds[i].name).copied().unwrap_or(1.0))
            }
            _ => plain(r, c),
        };

        let mut fits: Vec<Option<Fit>> = vec![];
        let mut curves = vec![];
        for (c, q) in m.compounds.iter().enumerate() {
            if internal == Some(c) {
                curves.push(json!({ "compound": q.name, "fit": null, "problem": null, "internal": true, "points": [] }));
                fits.push(None);
                continue;
            }
            // (run, amount, response, left out by hand, left out because it is zero)
            let points: Vec<(u32, f64, f64, bool, bool)> = rows.iter().filter(|r| r.role == "standard")
                .filter_map(|r| given(r, c).zip(response(r, c)).map(|(x, y)| (r.item.id, x, y, r.item.skip.contains(&q.name), x == 0.0 && m.calibration.weight != Weight::None)))
                .collect();
            let used: Vec<(f64, f64)> = points.iter().filter(|p| !p.3 && !p.4).map(|p| (p.1, p.2)).collect();
            let result = fit(&used, m.calibration.curve, m.calibration.weight);
            let f = result.as_ref().ok();
            let rows: Vec<Value> = points
                .iter()
                .map(|&(id, x, y, skip, zero)| {
                    let back = f.and_then(|f| f.amount(y));
                    json!({ "run": id, "amount": x, "response": y, "skipped": skip, "zero": zero, "back": back, "error_percent": back.filter(|_| x > 0.0).map(|b| (b / x - 1.0) * 100.0) })
                })
                .collect();
            let mut notes = vec![];
            if points.iter().any(|p| p.4) {
                notes.push("The standard with amount 0 is not on this curve, because weighting divides by the amount");
            }
            if f.is_some_and(Fit::turns) {
                notes.push("This curve turns down again within the range of the standards. A straight line or fewer standards will serve better");
            }
            curves.push(json!({ "compound": q.name, "fit": f, "problem": result.as_ref().err(), "notes": notes, "points": rows }));
            fits.push(result.ok());
        }
        // How wide each compound is in the standards. A peak hidden under it in a sample shows as extra width.
        let usual: Vec<Option<f64>> = (0..m.compounds.len()).map(|c| {
            let mut w: Vec<f64> = rows.iter().filter(|r| r.role == "standard").filter_map(|r| r.peaks[r.matches.peaks[c]?].width_half_min).collect();
            w.sort_by(f64::total_cmp);
            w.get(w.len() / 2).copied()
        }).collect();

        let mut runs = vec![];
        let mut values: Vec<Vec<Option<f64>>> = vec![];
        let (mut passed, mut failed) = (0, 0);
        for r in &rows {
            let (item, peaks) = (r.item, &r.peaks);
            let mut amounts = vec![];
            let mut checks = vec![];
            // Something that cannot be measured has not passed.
            let mut check = |compound: &str, what: &str, value: Option<f64>, limit: Option<f64>, least: bool| {
                if let Some(l) = limit {
                    let ok = value.is_some_and(|v| if least { v >= l } else { v.abs() <= l });
                    if ok { passed += 1 } else { failed += 1 }
                    checks.push(json!({ "compound": compound, "check": what, "value": value, "limit": l, "at_least": least, "pass": ok }));
                }
            };
            let tested = matches!(r.role, "standard" | "check");
            let mut row = vec![None; m.compounds.len()];
            for (c, q) in m.compounds.iter().enumerate() {
                let Some(k) = r.matches.peaks[c] else {
                    amounts.push(json!({ "compound": q.name, "peak": null, "amount": null, "note": "not found", "flags": [], "manual": false }));
                    // A compound that no standard contains is not expected in the checks either.
                    if tested && given(r, c) != Some(0.0) && rows.iter().any(|r| r.role == "standard" && r.matches.peaks[c].is_some()) {
                        check(&q.name, "Found", Some(0.0), Some(1.0), true);
                    }
                    continue;
                };
                let p = &peaks[k];
                let y = response(r, c);
                let f = fits[c].as_ref();
                let on_curve = f.zip(y).and_then(|(f, y)| f.amount(y));
                let value = on_curve.map(|v| if r.role == "standard" { v } else { v * item.dilution.unwrap_or(1.0) });
                let note = if internal == Some(c) {
                    Some("internal standard")
                } else if y.is_none() {
                    Some("internal standard not found")
                } else {
                    f.zip(y).and_then(|(f, y)| match on_curve {
                        None if y > f.response(f.low) => Some("above highest standard"),
                        None => Some("does not fit the curve"),
                        Some(v) if f.lod.is_some_and(|l| v < l) => Some("below detection limit"),
                        Some(v) if v < f.low * 0.999 && r.role != "standard" => Some("below lowest standard"),
                        Some(v) if v > f.high * 1.001 && r.role != "standard" => Some("above highest standard"),
                        Some(_) => None,
                    })
                };
                let error = value.zip(given(r, c).filter(|a| *a > 0.0)).map(|(v, n)| (v / n - 1.0) * 100.0);
                let mut flags = p.warnings.clone();
                if let Some(o) = rival(c, &m.compounds, peaks, &r.matches) {
                    flags.push(format!("A peak {:.0} times as large lies in the same time window, at {:.3} {along}. Check that this is the right one", o.area / p.area, o.retention_min));
                }
                if let Some((w, u)) = p.width_half_min.zip(usual[c]).filter(|(w, u)| r.role != "standard" && *w > 1.3 * u) {
                    flags.push(format!("{:.0}% wider than in the standards. Another peak may be hidden under it", (w / u - 1.0) * 100.0));
                }
                amounts.push(json!({ "compound": q.name, "peak": k, "amount": value, "note": note, "error_percent": error, "flags": flags, "manual": p.manual }));
                row[c] = value.or(y);
                if tested {
                    let l = &m.limits;
                    // Resolution counts towards the nearer neighbour, on whichever side it is.
                    let sides = [(k > 0).then(|| p.resolution), peaks.get(k + 1).map(|q| q.resolution)];
                    if sides.iter().any(Option::is_some) {
                        let worst = sides.into_iter().flatten().collect::<Option<Vec<f64>>>().map(|v| v.into_iter().fold(f64::MAX, f64::min));
                        check(&q.name, "Resolution", worst, l.min_resolution, true);
                    }
                    let fronts = p.tailing.is_some_and(|t| t < 1.0);
                    check(&q.name, "Tailing", p.tailing, if fronts { l.min_tailing } else { l.max_tailing }, fronts);
                    check(&q.name, "Plates", p.plates, l.min_plates, true);
                    // A computed trace has no noise to speak of, and then there is nothing to test.
                    if p.signal_to_noise.is_some() || p.noise_widths.is_none() {
                        check(&q.name, "Signal to noise", p.signal_to_noise, l.min_signal_to_noise, true);
                    }
                    if !item.skip.contains(&q.name) && error.is_some() {
                        check(&q.name, "Error %", error, l.max_error_percent, false);
                    }
                }
            }
            values.push(row);
            runs.push(json!({ "id": item.id, "file": r.run.file, "sample": r.name(), "role": r.role, "sha256": r.run.sha256, "noise": noise(&r.run.signals[r.signal].values), "notes": r.notes, "peaks": peaks, "amounts": amounts, "checks": checks }));
        }
        for (c, f) in fits.iter().enumerate() {
            if let (Some(f), Some(l)) = (f, m.limits.min_r2) {
                let ok = f.r2 >= l;
                if ok { passed += 1 } else { failed += 1 }
                curves[c]["pass"] = json!(ok);
            }
        }

        // Injections of the same thing: samples by name, standards and checks by what they hold.
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, r) in rows.iter().enumerate().filter(|(_, r)| r.role != "blank") {
            let what = if r.role == "unknown" { r.name().trim().to_lowercase() } else { format!("{:?} {:?}", r.item.amount, r.item.amounts) };
            groups.entry(format!("{} {what}", r.role)).or_default().push(i);
        }
        let mut repeats = vec![];
        for list in groups.values().filter(|g| g.len() > 1) {
            for (c, q) in m.compounds.iter().enumerate() {
                let v: Vec<f64> = list.iter().filter_map(|&i| values[i][c]).collect();
                let mean = v.iter().sum::<f64>() / v.len() as f64;
                if v.len() < 2 || !(mean > 0.0) {
                    continue;
                }
                let rsd = 100.0 * (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt() / mean;
                let ok = m.limits.max_rsd_percent.map(|l| rsd <= l);
                match ok { Some(true) => passed += 1, Some(false) => failed += 1, None => {} }
                repeats.push(json!({ "compound": q.name, "runs": list.iter().map(|&i| rows[i].item.id).collect::<Vec<_>>(), "count": v.len(), "mean": mean, "rsd_percent": rsd, "of": if fits[c].is_some() { "amount" } else { "response" }, "pass": ok }));
            }
        }

        // Responses at two wavelengths cannot share a calibration curve.
        let trace = |r: &Row| r.run.signals[r.signal].name.clone();
        let mut problems = vec![];
        for r in rows.iter().filter(|r| r.run.signals[r.signal].axis != axis) {
            failed += 1;
            let theirs = r.run.signals[r.signal].along();
            problems.push(json!({ "run": r.item.id, "problem": format!("measured in {theirs}, while the method counts in {along}. Its peaks were found with automatic settings, and no compounds were looked for") }));
        }
        if let Some(first) = rows.iter().find(|r| r.role == "standard" && r.matches.peaks.iter().any(Option::is_some)).map(trace) {
            for r in rows.iter().filter(|r| r.role != "blank" && r.run.signals[r.signal].axis == axis && trace(r) != first) {
                failed += 1;
                problems.push(json!({ "run": r.item.id, "problem": format!("measured on {}, while the first standard was measured on {first}", trace(r)) }));
            }
        }
        Ok(json!({ "engine": crate::VERSION, "runs": runs, "curves": curves, "repeats": repeats, "problems": problems, "passed": passed, "failed": failed, "peak_width_min": set.peak_width_min, "widening": set.widening, "axis": axis }))
    }
}

impl Run {
    fn take(&mut self, r: io::Read) {
        (self.format, self.sample, self.acquired, self.operator, self.method) = (r.format.into(), r.sample, r.acquired, r.operator, r.method);
        (self.signals, self.marks, self.notes, self.hints) = (r.signals, r.marks, r.notes, r.hints);
    }
}

/// One run on its way through a sequence.
struct Row<'a> {
    item: &'a Item,
    run: &'a Run,
    role: &'a str,
    signal: usize,
    peaks: Vec<Peak>,
    /// Which peak each compound is.
    matches: Matches,
    notes: Vec<String>,
}

impl Row<'_> {
    fn name(&self) -> &str {
        self.item.sample.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(&self.run.sample)
    }
}

/// The area between the trace and a straight line from one time and level to another.
fn area_above(s: &Signal, [a, b]: [[f64; 2]; 2]) -> Option<f64> {
    let last = s.values.len().checked_sub(1)?;
    let height = |t: f64| {
        let x = ((t - s.start_min) / s.step_min).clamp(0.0, last as f64);
        let i = (x as usize).min(last.saturating_sub(1));
        let y = s.values[i] + (s.values[(i + 1).min(last)] - s.values[i]) * (x - i as f64);
        y - (a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]))
    };
    // Every sampled point in between, and the two ends, which seldom fall on one.
    let (i, j) = (((a[0] - s.start_min) / s.step_min).ceil().max(0.0) as usize, ((b[0] - s.start_min) / s.step_min).floor().min(last as f64) as usize);
    let mut times = vec![a[0]];
    times.extend((i..=j).map(|k| s.time(k)));
    times.push(b[0]);
    Some(times.windows(2).map(|w| (w[1] - w[0]) * s.area_factor() * (height(w[0]) + height(w[1])) / 2.0).sum())
}

/// The same work on every item, side by side where the machine has the hands for it. A browser has one.
fn side_by_side<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    if hands < 2 {
        return items.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let one = || -> Vec<(usize, R)> { std::iter::from_fn(|| Some(next.fetch_add(1, Relaxed)).filter(|i| *i < items.len())).map(|i| (i, work(&items[i]))).collect() };
    let mut done: Vec<(usize, R)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..hands).map(|_| s.spawn(one)).collect();
        all.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Refuses settings that cannot be meant.
fn sensible(m: &Method) -> Result<(), String> {
    let i = &m.integration;
    if i.peak_width_min.is_some_and(|w| !(w > 0.0)) {
        return Err("Peak width must be above zero".into());
    }
    if i.widening.is_some_and(|w| !(0.0..1.0).contains(&w)) {
        return Err("Widening is the part of its time that a peak is wide, so it lies between 0 and 1".into());
    }
    if i.from_min.zip(i.to_min).is_some_and(|(a, b)| a >= b) {
        return Err("The time window ends before it starts".into());
    }
    for (k, c) in m.compounds.iter().enumerate() {
        if !(c.window_min > 0.0) {
            return Err(format!("{}: the window must be above zero", c.name));
        }
        if m.compounds[..k].iter().any(|o| o.name == c.name) {
            return Err(format!("Two compounds are called {}", c.name));
        }
    }
    match &m.calibration.internal {
        Some(n) if !m.compounds.iter().any(|c| c.name == *n) => Err(format!("The internal standard {n} is not in the list of compounds")),
        _ => Ok(()),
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
