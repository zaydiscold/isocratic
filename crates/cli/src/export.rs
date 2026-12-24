//! Writes results for other programs. Never replaces a file.
use crate::session::{from_base64, may_write, settings, trouble, Session};
use serde_json::{json, Value};
use std::{fs, io::{ErrorKind, Write}, path::{Path, PathBuf}};

fn kind(to: &Path) -> Result<&'static str, String> {
    match to.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("cdf") => Ok("aia"),
        Some("xlsx") => Ok("xlsx"),
        Some("csv") => Ok("csv"),
        _ => Err(format!("{}: the name of the new file says what it becomes. End it in .cdf, .xlsx or .csv", to.display())),
    }
}

/// A saved project ends in .isocratic, one written by hand in .json. Anything else is a run.
pub fn is_project(file: &str) -> bool {
    file == "demo" && !Path::new(file).exists() || Path::new(file).extension().is_some_and(|e| ["isocratic", "json"].iter().any(|w| e.eq_ignore_ascii_case(w)))
}

/// `from` is a project or a single run. `o` holds the options of `peaks`, which only a run takes.
pub fn file(s: &mut Session, from: &str, to: &str, o: &Value) -> Result<Value, String> {
    // Everything that could go wrong with the new name is said before any work is done.
    kind(Path::new(to))?;
    may_write(to, &["xlsx", "csv", "cdf"])?;
    let empty = |v: &Value| v.as_object().is_none_or(|o| o.values().all(Value::is_null));
    if is_project(from) {
        if !empty(&settings(o)) || !o["signal"].is_null() || !o["void"].is_null() {
            return Err("a project holds its own settings, so options do nothing here".into());
        }
        let home = Path::new(from).parent().unwrap_or(Path::new("."));
        return project(s, &Session::project(from)?, home, to);
    }
    let mut run = json!({ "file": from, "path": Path::new(from).file_name().map(|n| n.to_string_lossy().into_owned()), "signal": o["signal"] });
    if !s.time_unit.is_null() {
        run["time_unit"] = s.time_unit.clone();
    }
    if !s.injection.is_null() {
        run["injection"] = s.injection.clone();
    }
    let p = json!({ "method": { "integration": settings(o), "void_min": o["void"] }, "runs": [run] });
    project(s, &p, Path::new(from).parent().unwrap_or(Path::new(".")), to)
}

pub fn project(s: &mut Session, p: &Value, home: &Path, to: &str) -> Result<Value, String> {
    let to = Path::new(to);
    let mut ask = s.ready(p, home)?;
    ask["kind"] = json!(kind(to)?);
    let mut out = s.engine.call("export", ask, &[])?;
    let made = out["files"].as_array().map_or(&[][..], Vec::as_slice);
    // One AIA file holds one run, so several get a number and the name of their run.
    let places = made.len().to_string().len();
    let names: Vec<PathBuf> = made.iter().enumerate().map(|(i, f)| {
        if made.len() == 1 {
            return to.to_path_buf();
        }
        to.with_file_name(format!("{}-{:0places$}-{}", to.file_stem().unwrap_or_default().to_string_lossy(), i + 1, f["name"].as_str().unwrap_or("run.cdf")))
    }).collect();
    if let Some(there) = names.iter().find(|n| n.exists()) {
        return Err(format!("{} already exists. Choose another name", there.display()));
    }
    let mut done: Vec<&PathBuf> = vec![];
    for (name, f) in names.iter().zip(made) {
        let bytes = f["data"].as_str().and_then(from_base64).ok_or("the export came out damaged")?;
        let result = fs::OpenOptions::new().write(true).create_new(true).open(name).and_then(|mut file| {
            done.push(name);
            file.write_all(&bytes)
        });
        if let Err(e) = result {
            // Half a set is worse than none. Only files that were made just now go away again.
            done.iter().for_each(|n| { let _ = fs::remove_file(n); });
            return Err(if e.kind() == ErrorKind::AlreadyExists { format!("{} already exists. Choose another name", name.display()) } else { format!("{}: {}", name.display(), trouble(&e)) });
        }
    }
    Ok(json!({ "saved": names.iter().map(|n| n.display().to_string()).collect::<Vec<_>>(), "notes": out["notes"].take() }))
}
