//! The way to a window of the Mac app that a person has let agents into. The app listens on a
//! private socket in the person's own folder, and only while the person has it switched on.
use crate::session::Session;
use serde_json::{json, Value};

/// The pages of the app, in small letters.
pub const PAGES: [&str; 11] = ["review", "spectra", "compare", "together", "plan", "sequence", "calibration", "results", "checks", "method", "audit trail"];

/// The fields of a tool that speaks to a window.
pub fn takes(own: Value) -> Value {
    let mut all = own;
    all["window"] = json!({ "type": "integer", "minimum": 1, "description": "Which window, when more than one lets agents in" });
    all
}

#[cfg(not(unix))]
pub fn ask(_: &mut Session, _: &str, _: &Value) -> Result<Value, String> {
    Err("live control works only on a Mac so far. Use process_sequence and save_project, and let the person open the file".into())
}

#[cfg(unix)]
pub fn ask(s: &mut Session, what: &str, a: &Value) -> Result<Value, String> {
    use std::{io::{BufRead, BufReader, Read, Write}, os::unix::net::UnixStream, path::PathBuf, time::Duration};
    const CLOSED: &str = "No Isocratic window is letting agents in. Ask the person to open Isocratic on this Mac and choose Let Agents See This Window from the File menu";
    /// A picture of the window is the longest thing it sends.
    const LONGEST: u64 = 16_000_000;
    let folder = match std::env::var_os("ISOCRATIC_LIVE") {
        Some(f) => PathBuf::from(f),
        None => PathBuf::from(std::env::var_os("HOME").ok_or(CLOSED)?).join(".isocratic/live"),
    };
    let mut open: Vec<(u64, UnixStream)> = std::fs::read_dir(&folder).into_iter().flatten().flatten().filter_map(|e| {
        let number = e.file_name().to_str()?.strip_suffix(".sock")?.parse().ok()?;
        // What a crash left behind does not answer.
        Some((number, UnixStream::connect(e.path()).ok()?))
    }).collect();
    open.sort_by_key(|w| w.0);
    let list = |open: &[(u64, UnixStream)]| open.iter().map(|w| w.0.to_string()).collect::<Vec<_>>().join(", ");
    let (number, line) = match a["window"].as_f64().map(|w| w as u64) {
        Some(w) => {
            let k = open.iter().position(|o| o.0 == w).ok_or_else(|| if open.is_empty() { CLOSED.into() } else { format!("no window {w} lets agents in. Open now: {}", list(&open)) })?;
            open.swap_remove(k)
        }
        None if open.len() > 1 => return Err(format!("{} windows let agents in. Pass window: {}", open.len(), list(&open))),
        None => open.pop().ok_or(CLOSED)?,
    };
    let gone = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => "the window did not answer in time. It may be busy or showing a dialog. Try again".to_string(),
        _ => format!("the window closed the line: {e}"),
    };
    let wait = Some(Duration::from_secs(20));
    line.set_read_timeout(wait).and_then(|_| line.set_write_timeout(wait)).map_err(gone)?;
    let mut args = a.clone();
    args.as_object_mut().map(|o| o.remove("window"));
    let who = s.agent.clone().unwrap_or_default();
    let text = json!({ "ask": what, "args": args, "agent": { "name": who.name, "version": who.version } }).to_string();
    (&line).write_all(format!("{text}\n").as_bytes()).map_err(gone)?;
    let mut back = vec![];
    BufReader::new((&line).take(LONGEST)).read_until(b'\n', &mut back).map_err(gone)?;
    if back.is_empty() {
        return Err("the window closed the line without an answer. The person may have shut agents out".into());
    }
    let mut v: Value = serde_json::from_slice(&back).map_err(|_| "the window sent something that is not an answer")?;
    if let Some(e) = v["error"].as_str() {
        return Err(e.into());
    }
    let mut ok = v["ok"].take();
    if ok.is_object() {
        ok["window"] = json!(number);
    }
    Ok(ok)
}
