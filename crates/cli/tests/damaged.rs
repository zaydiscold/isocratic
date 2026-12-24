//! What a stranger's folder or file may not do to the program or to the terminal it runs in.
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Write}, path::PathBuf, process::{Command, Stdio}, sync::mpsc, thread, time::Duration};

const BIN: &str = env!("CARGO_BIN_EXE_isocratic");

struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("isocratic-damaged-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Place(p)
    }
}
impl Drop for Place {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

/// One peak at 3 minutes, on a baseline that climbs away at the end when `high`.
fn trace(high: bool) -> String {
    let y = |t: f64| 100.0 * (-0.5 * ((t - 3.0) / 0.05).powi(2)).exp() + if high && t > 5.5 { 400.0 * (t - 5.5) } else { 0.0 } + (t * 7919.0).sin() * 0.02;
    (0..1800).fold("Time (min),mAU\n".into(), |s, i| { let t = i as f64 / 300.0; format!("{s}{t:.5},{:.5}\n", y(t)) })
}

#[cfg(unix)]
#[test]
fn a_folder_with_links_to_itself_is_watched_like_any_other() {
    let p = Place::new("links");
    let run = p.0.join("run.D");
    fs::create_dir(&run).unwrap();
    fs::write(run.join("note.txt"), "x").unwrap();
    // Two of them double the work at every level, and there is no lowest level.
    for name in ["a", "b"] { std::os::unix::fs::symlink(".", run.join(name)).unwrap() }
    let mut c = Command::new(BIN).current_dir(&p.0).args(["watch", ".", "--csv"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (tell, hear) = mpsc::channel();
    let other = tell.clone();
    let (out, err) = (c.stdout.take().unwrap(), c.stderr.take().unwrap());
    thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(|l| { let _ = tell.send(l); }));
    thread::spawn(move || BufReader::new(err).lines().map_while(Result::ok).for_each(|l| { let _ = other.send(l); }));
    let until = |word: &str| (0..10).find_map(|_| hear.recv_timeout(Duration::from_secs(20)).ok().filter(|l| l.contains(word)));
    // The word to the person and the head of the table come on two ways, so either may be first.
    let (mut word, mut head) = (false, false);
    let end = std::time::Instant::now() + Duration::from_secs(60);
    while !(word && head) && std::time::Instant::now() < end {
        let Ok(l) = hear.recv_timeout(Duration::from_secs(20)) else { break };
        word |= l.contains("Watching");
        head |= l.contains("file,");
    }
    fs::write(p.0.join("new.csv"), trace(false)).unwrap();
    let row = until("new.csv");
    let _ = c.kill();
    let _ = c.wait();
    assert!(word && head, "it never began");
    assert!(row.is_some(), "the new run was not measured");
}

/// A program may let an agent call a tool that only reads without asking the person.
#[test]
fn a_tool_that_can_write_a_file_does_not_say_that_it_only_reads() {
    let mut c = Command::new(BIN).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    for m in [json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }), json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })] {
        writeln!(i, "{m}").unwrap();
    }
    drop(i);
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    let r: Value = serde_json::from_str(out.lines().nth(1).unwrap()).unwrap();
    let (mut write, mut read) = (vec![], vec![]);
    for t in r["result"]["tools"].as_array().unwrap() {
        let (name, only) = (t["name"].as_str().unwrap(), &t["annotations"]["readOnlyHint"]);
        if t["inputSchema"]["properties"]["save_as"].is_null() { if only == true { read.push(name) } } else { assert_eq!(only, false, "{name}"); write.push(name) }
    }
    for name in ["look", "find_peaks", "process_sequence", "run_demo", "save_project"] { assert!(write.contains(&name), "{name}: {write:?}") }
    for name in ["read_folder", "read_run", "read_trace", "verify_project"] { assert!(read.contains(&name), "{name}: {read:?}") }
}

#[test]
fn the_table_of_peaks_is_clean_and_says_what_the_words_say() {
    let p = Place::new("table");
    let name = if cfg!(unix) { "a\u{1b}[31m\u{202e}b.csv" } else { "a\u{202e}b.csv" };
    fs::write(p.0.join(name), trace(true)).unwrap();
    let of = |form: &[&str]| { let o = Command::new(BIN).current_dir(&p.0).args(["peaks", "."]).args(form).output().unwrap(); String::from_utf8(o.stdout).unwrap() };
    let csv = of(&["--csv"]);
    assert!(csv.lines().count() > 1 && !csv.contains(['\u{1b}', '\u{202e}']) && csv.contains('\u{FFFD}'), "{csv:?}");
    // The run says something about itself that no single peak says.
    let run: Value = serde_json::from_str(of(&["--json"]).lines().next().unwrap()).unwrap();
    let notes = run["notes"].as_array().unwrap();
    assert!(!notes.is_empty(), "{run}");
    for n in notes {
        let n = n.as_str().unwrap().trim_end_matches('.').replace('"', "\"\"");
        assert!(csv.lines().skip(1).all(|l| l.contains(&n)), "{n}\n{csv}");
    }
}
