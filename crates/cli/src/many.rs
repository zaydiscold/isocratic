//! Peaks of one run or of thousands, and of runs that are still to come.
use crate::{folder, quiet, say, session::{outward, tidy, Session}, table, words};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::Path, sync::{atomic::{AtomicUsize, Ordering}, Mutex}, thread, time::{Duration, SystemTime}};

/// The columns of the one long table. They never change with the data.
const COLUMNS: [(&str, &str); 24] = [
    ("file", ""), ("injection", ""), ("sample", "sample"), ("signal", "signal"), ("peak", ""), ("retention", "retention_min"), ("start", "start_min"), ("end", "end_min"), ("width_half", "width_half_min"), ("height", "height"), ("area", "area"), ("area_percent", "area_percent"),
    ("resolution", "resolution"), ("tailing", "tailing"), ("asymmetry", "asymmetry"), ("plates", "plates"), ("signal_to_noise", "signal_to_noise"), ("retention_factor", "retention_factor"), ("measured_in", "measured_in"), ("signal_unit", "units"), ("area_unit", "area_unit"), ("warnings", ""), ("note", ""), ("sha256", "sha256"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Form { Words, Csv, Json, Summary }

/// One run, or why there is none.
struct Done { file: String, injection: Value, result: Result<Value, String> }

/// Every run in a file. An archive holds several.
fn measure(file: &str, o: &Value) -> Vec<Done> {
    let mut s = Session { time_unit: o["time_unit"].clone(), injection: o["injection"].clone(), ..Session::default() };
    let inside = if file == "-" { None } else { s.inside(file).ok().flatten() };
    let list = || inside.iter().flat_map(|v| v["injections"].as_array().into_iter().flatten());
    let which: Vec<Value> = match &o["injection"] {
        Value::Null if inside.is_some() => list().filter(|i| i["note"].is_null()).map(|i| i["injection"].clone()).collect(),
        // Asked for by name, it still goes by its number, as everywhere else.
        w => vec![list().find(|i| w.is_string() && i["name"] == *w).map_or(w, |i| &i["injection"]).clone()],
    };
    which.into_iter().map(|injection| {
        s.fresh();
        (s.time_unit, s.injection) = (o["time_unit"].clone(), injection.clone());
        Done { file: file.into(), result: s.peaks(file, o), injection }
    }).collect()
}

/// Names come from files, and a table on a screen must not steer it any more than words do.
fn csv_row(cells: &[Value]) -> String {
    let clean = |c: &Value| match c { Value::String(s) => json!(tidy(s)), c => c.clone() };
    cells.iter().map(|c| table::cell(&clean(c), false)).collect::<Vec<_>>().join(",") + "\n"
}
fn head() -> String {
    COLUMNS.map(|c| c.0).join(",") + "\n"
}

/// One run as rows. A run without a peak has a row too, or nobody would see that it is missing.
fn rows(d: &Done) -> String {
    let empty = Value::Null;
    let (r, note) = match &d.result { Ok(r) => (r, "no peak stands clear of the noise".to_string()), Err(e) => (&empty, format!("could not be read: {e}")) };
    // About the peak, then about the whole run: what was measured in it, and what the file left open.
    let said = |p: &Value| {
        let mut all: Vec<String> = vec![];
        for t in [&p["warnings"], &r["notes"], &r["file_notes"]].into_iter().flat_map(|l| l.as_array().into_iter().flatten()).filter_map(Value::as_str) {
            let t = t.trim_end_matches('.').to_string();
            if !all.contains(&t) { all.push(t) }
        }
        all.join(". ")
    };
    let row = |p: &Value, k: Value, note: &str| csv_row(&COLUMNS.map(|(name, field)| match name {
        "file" => json!(d.file),
        "injection" => d.injection.clone(),
        "peak" => k.clone(),
        "warnings" => json!(said(p)),
        "note" => json!(note),
        _ if ["sample", "signal", "measured_in", "units", "area_unit", "sha256"].contains(&field) => r[field].clone(),
        _ => p[field].clone(),
    }));
    match r["peaks"].as_array().filter(|l| !l.is_empty()) {
        Some(l) => l.iter().enumerate().map(|(k, p)| row(p, json!(k + 1), "")).collect(),
        None => row(&empty, Value::Null, &note),
    }
}

/// Prints one run. Says whether anybody still reads.
fn show(d: Done, form: Form, first: bool) -> bool {
    let name = if d.injection.is_null() { d.file.clone() } else { format!("{} injection {}", d.file, d.injection) };
    if let Err(e) = &d.result { eprintln!("isocratic: {}", tidy(e)) }
    match (form, d.result) {
        (Form::Csv, result) => say(&rows(&Done { file: d.file, injection: d.injection, result })),
        (Form::Json | Form::Summary, Ok(run)) => {
            let mut run = if form == Form::Summary {
                let mut short = crate::brief::one_file(&run);
                crate::session::in_its_unit(&mut short);
                short
            } else {
                // The same last step as for a sequence, which numbers the peaks and names the units.
                let mut v = json!({ "runs": [run] });
                outward(&mut v);
                v["runs"][0].take()
            };
            run["path"] = json!(d.file);
            if !d.injection.is_null() { run["injection"] = d.injection }
            say(&format!("{}\n", quiet(&run.to_string())))
        }
        (Form::Json | Form::Summary, Err(e)) => say(&format!("{}\n", quiet(&json!({ "path": d.file, "injection": d.injection, "error": e }).to_string()))),
        (Form::Words, Ok(run)) => say(&format!("{}{}", if first { "" } else { "\n\n" }, words::safe(&words::peaks(&run, &name)))),
        (Form::Words, Err(_)) => true,
    }
}

/// `isocratic peaks`: as many files at a time as the computer has room for, printed in the order
/// they were named. Gives the exit code.
pub fn peaks(from: &[String], o: &Value, form: Form) -> Result<i32, String> {
    let files = folder::expand(from)?;
    let hands = thread::available_parallelism().map_or(2, |n| n.get()).min(files.len());
    let (mut code, mut first) = (0, true);
    if form == Form::Csv && !say(&head()) { return Ok(0) }
    // In portions, so that results which wait for their turn cannot fill the memory.
    for part in files.chunks(hands.max(1) * 8) {
        let (next, done) = (AtomicUsize::new(0), Mutex::new(HashMap::new()));
        thread::scope(|t| for _ in 0..hands.min(part.len()) {
            t.spawn(|| while let Some((k, f)) = { let k = next.fetch_add(1, Ordering::Relaxed); part.get(k).map(|f| (k, f)) } {
                // A fault in one file must not cost the others.
                let all = std::panic::catch_unwind(|| measure(f, o)).unwrap_or_else(|_| vec![Done { file: f.clone(), injection: Value::Null, result: Err(format!("{f}: Isocratic failed on this file. That is a mistake in Isocratic, not in your data")) }]);
                done.lock().unwrap_or_else(|e| e.into_inner()).insert(k, all);
            });
        });
        let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
        for d in (0..part.len()).filter_map(|k| done.remove(&k)).flatten() {
            if d.result.is_err() { code = 1 }
            if !show(d, form, std::mem::take(&mut first)) { return Ok(0) }
        }
    }
    Ok(code)
}

/// What tells that a file has not changed: its size and its time, with everything in it for a folder.
/// Inside a folder a link to another folder is not followed, since it can lead back to where it lies.
fn stamp(p: &Path) -> Option<(u64, SystemTime)> {
    let m = fs::metadata(p).ok()?;
    let own = (m.len(), m.modified().ok()?);
    if !m.is_dir() { return Some(own) }
    let leads_away = |p: &Path| p.is_dir() && fs::symlink_metadata(p).map_or(true, |m| m.file_type().is_symlink());
    Some(fs::read_dir(p).ok()?.flatten().map(|e| e.path()).filter(|p| !leads_away(p)).filter_map(|p| stamp(&p)).fold((0, own.1), |a, b| (a.0 + b.0, a.1.max(b.1))))
}

/// `isocratic watch`: measures each run once its file stands still. Ends only with an error, or when
/// nobody reads any more.
pub fn watch(home: &str, o: &Value, form: Form) -> Result<i32, String> {
    const PAUSE: Duration = Duration::from_secs(1);
    if !Path::new(home).is_dir() { return Err(format!("{home}: there is no such folder")) }
    let look = || -> Vec<(String, (u64, SystemTime))> { folder::expand(&[home.to_string()]).unwrap_or_default().into_iter().filter_map(|f| { let s = stamp(Path::new(&f))?; Some((f, s)) }).collect() };
    let mut done: HashMap<String, (u64, SystemTime)> = if o["all"] == true { HashMap::new() } else { look().into_iter().collect() };
    let mut before: HashMap<String, (u64, SystemTime)> = HashMap::new();
    // On the other channel, so that a table stays a table.
    eprintln!("Watching {}. {} there already. Stop with Ctrl and C", tidy(home), if done.is_empty() { "No run looked past".into() } else { format!("{} runs", done.len()) });
    if form == Form::Csv && !say(&head()) { return Ok(0) }
    let mut first = true;
    loop {
        if !Path::new(home).is_dir() { return Err(format!("{home}: this folder is gone")) }
        let now = look();
        for (f, s) in &now {
            // Two looks a second apart that find the same: the instrument has let go of it.
            if s.0 == 0 || done.get(f) == Some(s) || before.get(f) != Some(s) { continue }
            done.insert(f.clone(), *s);
            for d in measure(f, o) {
                if !show(d, form, std::mem::take(&mut first)) { return Ok(0) }
            }
        }
        before = now.into_iter().collect();
        thread::sleep(PAUSE);
    }
}
