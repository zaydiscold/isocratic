//! The private door of the Mac app, tested with the very code the app runs and the real agent
//! server at the other end. A small stand-in answers in place of the page.
#![cfg(unix)]
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Read, Write}, os::unix::{fs::PermissionsExt, net::UnixStream}, path::PathBuf, process::{Command, Stdio}, sync::{Arc, Mutex}};

#[allow(dead_code)]
#[path = "../../../apps/desktop/src/live.rs"]
mod door;
use door::Live;

/// A program started at the very moment another test opens a socket inherits it on a Mac, and then
/// that socket still answers after it was closed. So the two take turns.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
fn turn() -> std::sync::MutexGuard<'static, ()> { ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner()) }

/// Mac socket paths may hold only about 100 letters, so this stays short.
fn place(name: &str) -> PathBuf {
    let p = PathBuf::from(format!("/tmp/iso-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    p
}
fn echo(p: &PathBuf) -> Live {
    Live::open(p, Arc::new(|q| if q["args"]["fail"] == true { Err("as asked".into()) } else { Ok(q) })).unwrap()
}
fn socket(p: &PathBuf) -> PathBuf { p.join(format!("{}.sock", std::process::id())) }
fn say(s: &mut UnixStream, line: &[u8]) -> Value {
    s.write_all(line).unwrap();
    s.write_all(b"\n").unwrap();
    let mut l = String::new();
    BufReader::new(s.try_clone().unwrap()).read_line(&mut l).unwrap();
    serde_json::from_str(&l).unwrap_or(Value::Null)
}
/// Calls one tool of `isocratic mcp` with the door in this folder.
fn tool(p: &PathBuf, name: &str, args: Value) -> Value {
    let mut c = { let _turn = turn(); Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").env("ISOCRATIC_LIVE", p).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap() };
    let mut to = c.stdin.take().unwrap();
    writeln!(to, "{}", json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-11-25", "clientInfo": { "name": "tester", "version": "3" } } })).unwrap();
    writeln!(to, "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).unwrap();
    drop(to);
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    serde_json::from_str::<Value>(out.lines().last().unwrap()).unwrap()["result"].clone()
}

#[test]
fn only_this_person_can_reach_it_and_only_while_it_is_open() {
    let p = place("mode");
    fs::create_dir(&p).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    // What a crash left behind is cleared away. Files of others stay.
    { let _turn = turn(); drop(std::os::unix::net::UnixListener::bind(p.join("1.sock")).unwrap()) }
    fs::write(p.join("notes.txt"), "x").unwrap();
    let live = echo(&p);
    let mode = |f: &PathBuf| fs::metadata(f).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&p), mode(&socket(&p))), (0o700, 0o600));
    assert!(!p.join("1.sock").exists() && p.join("notes.txt").exists());
    drop(live);
    assert!(!socket(&p).exists() && UnixStream::connect(socket(&p)).is_err());
    // It can be opened again.
    drop(echo(&p));
    // A link in place of the folder is refused.
    let link = place("link");
    std::os::unix::fs::symlink(&p, &link).unwrap();
    assert!(Live::open(&link, Arc::new(Ok)).is_err());
    fs::remove_file(link).unwrap();
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn it_passes_on_five_questions_and_nothing_else() {
    let p = place("ask");
    let _live = echo(&p);
    let mut s = UnixStream::connect(socket(&p)).unwrap();
    assert_eq!(say(&mut s, br#"{"ask":"status","agent":{"name":"a\u001b[2J","version":"1"},"extra":1}"#), json!({ "ok": { "ask": "status", "args": {}, "agent": { "name": "a[2J", "version": "1" } } }));
    for bad in [&b"{"[..], b"\xff\xff", b"5", b"{}", br#"{"ask":"accept"}"#, br#"{"ask":"eval","args":{}}"#, br#"{"ask":"status","args":[1]}"#, br#"{"ask":"status","args":{"fail":true}}"#] {
        assert!(say(&mut s, bad)["error"].is_string(), "{}", String::from_utf8_lossy(bad));
    }
    // Two questions in one breath get two answers.
    s.write_all(b"{\"ask\":\"look\"}\n{\"ask\":\"show\"}\n").unwrap();
    let mut both = BufReader::new(s.try_clone().unwrap()).lines();
    assert!(both.next().unwrap().unwrap().contains("look") && both.next().unwrap().unwrap().contains("show"));
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn floods_and_endless_questions_are_cut_off() {
    let p = place("flood");
    let live = echo(&p);
    let mut s = UnixStream::connect(socket(&p)).unwrap();
    let refused = (0..40).filter(|_| say(&mut s, br#"{"ask":"status"}"#)["error"].as_str().is_some_and(|e| e.contains("too many"))).count();
    assert!((1..=20).contains(&refused), "{refused} of 40 refused");
    drop(s);
    let mut s = UnixStream::connect(socket(&p)).unwrap();
    let _ = s.write_all(&vec![b'x'; (1 << 20) + 9000]);
    let mut back = String::new();
    let _ = s.read_to_string(&mut back);
    assert!(back.is_empty() || back.contains("longer than 1 MB"), "{back}");
    // A few programs at a time. The door still answers when they are gone.
    let held: Vec<UnixStream> = (0..4).map(|_| UnixStream::connect(socket(&p)).unwrap()).collect();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let mut fifth = UnixStream::connect(socket(&p)).unwrap();
    let mut l = String::new();
    BufReader::new(fifth.try_clone().unwrap()).read_line(&mut l).unwrap();
    assert!(l.contains("too many programs"), "{l}");
    let _ = fifth.write_all(b"x");
    drop(held);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut s = UnixStream::connect(socket(&p)).unwrap();
    assert!(say(&mut s, br#"{"ask":"status"}"#)["ok"].is_object());
    // Shut while a program is still on the line: it hears no more.
    drop(live);
    assert!(say(&mut s, br#"{"ask":"status"}"#)["ok"].is_null());
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn the_agent_server_speaks_to_the_window() {
    let p = place("mcp");
    let closed = tool(&p, "app_status", json!({}));
    assert!(closed["isError"] == true && closed["content"][0]["text"].as_str().unwrap().starts_with("No Isocratic window is letting agents in"), "{closed}");
    let seen = Arc::new(Mutex::new(vec![]));
    let heard = seen.clone();
    let _live = Live::open(&p, Arc::new(move |q: Value| {
        heard.lock().unwrap().push(q.clone());
        Ok(if q["ask"] == "look" { json!({ "page": "review", "picture": "iVBORw0KGgo=" }) } else { json!({ "state": "abc" }) })
    })).unwrap();
    let me = std::process::id();
    let r = tool(&p, "app_status", json!({}));
    assert_eq!(r["structuredContent"], json!({ "state": "abc", "window": me }), "{r}");
    let r = tool(&p, "app_look", json!({ "window": me }));
    assert_eq!((&r["content"][1]["type"], &r["structuredContent"]["picture"]), (&json!("image"), &Value::Null), "{r}");
    let change = json!([{ "run": 1, "edit": { "kind": "split", "at_min": 3 } }]);
    tool(&p, "app_propose", json!({ "state": "abc", "reason": "why", "changes": change }));
    let heard = seen.lock().unwrap().clone();
    assert_eq!(heard[2], json!({ "ask": "propose", "args": { "state": "abc", "reason": "why", "changes": change }, "agent": { "name": "tester", "version": "3" } }));
    assert_eq!(tool(&p, "app_show", json!({"page":"compare"}))["isError"], false);
    // The shell uses the same gate and cannot accept a proposal either.
    let answer = { let _turn = turn(); Command::new(env!("CARGO_BIN_EXE_isocratic")).args(["call","app_status"]).env("ISOCRATIC_LIVE", &p).output().unwrap() };
    assert_eq!(serde_json::from_slice::<Value>(&answer.stdout).unwrap()["state"], "abc");
    // Slips never reach the window.
    for (name, args) in [("app_propose", json!({ "state": "abc", "reason": "", "changes": change })), ("app_propose", json!({ "state": "abc", "reason": "x", "changes": [{ "run": 1, "edit": { "kind": "accept" } }] })), ("app_show", json!({ "page": "settings" })), ("app_status", json!({ "window": 1 }))] {
        assert_eq!(tool(&p, name, args)["isError"], true);
    }
    assert_eq!(seen.lock().unwrap().len(), 5);
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn no_tool_can_accept() {
    let mut c = { let _turn = turn(); Command::new(env!("CARGO_BIN_EXE_isocratic")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap() };
    writeln!(c.stdin.take().unwrap(), "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).unwrap();
    let r: Value = serde_json::from_slice(&c.wait_with_output().unwrap().stdout).unwrap();
    for t in r["result"]["tools"].as_array().unwrap().iter().filter(|t| t["name"].as_str().unwrap().starts_with("app_")) {
        assert!(!t["inputSchema"]["properties"].as_object().unwrap().keys().any(|k| k.contains("accept") || k == "confirm"), "{t}");
        assert!(["app_status", "app_show", "app_look", "app_propose", "app_proposal"].contains(&t["name"].as_str().unwrap()));
    }
}
