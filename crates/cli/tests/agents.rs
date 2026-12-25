//! What an agent can rely on: the protocol holds under bad input, slips are named, nothing that
//! failed is left out of a short answer, and nothing an agent does is signed as a person's work.
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Child, ChildStdin, ChildStdout, Command, Stdio}};

const BIN: &str = env!("CARGO_BIN_EXE_isocratic");

/// A server that stays open, so a test sees whether it is still alive after each message.
struct Server { child: Child, to: ChildStdin, from: BufReader<ChildStdout>, n: u64 }
impl Server {
    fn new() -> Self {
        let mut child = Command::new(BIN).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let (to, from) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        Server { child, to, from, n: 0 }
    }
    fn raw(&mut self, line: &[u8]) {
        self.to.write_all(line).unwrap();
        self.to.write_all(b"\n").unwrap();
    }
    fn next(&mut self) -> Value {
        let mut l = String::new();
        self.from.read_line(&mut l).unwrap();
        serde_json::from_str(&l).unwrap_or_else(|e| panic!("{e}: {l:?}"))
    }
    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.n += 1;
        let m = json!({ "jsonrpc": "2.0", "id": self.n, "method": method, "params": params });
        self.raw(m.to_string().as_bytes());
        let r = self.next();
        assert_eq!(r["id"], self.n, "{r}");
        r
    }
    fn hello(name: &str) -> Self {
        let mut s = Self::new();
        s.ask("initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": name, "version": "1.2" } }));
        s
    }
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.ask("tools/call", json!({ "name": tool, "arguments": arguments }))["result"].clone()
    }
    fn ok(&mut self, tool: &str, a: Value) -> Value {
        let r = self.call(tool, a);
        assert_eq!(r["isError"], false, "{tool}: {r}");
        r["structuredContent"].clone()
    }
    fn no(&mut self, tool: &str, a: Value) -> String {
        let r = self.call(tool, a);
        assert_eq!(r["isError"], true, "{tool}: {r}");
        r["content"][0]["text"].as_str().unwrap().into()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("isocratic-agents-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn file(&self, name: &str) -> String { self.0.join(name).to_str().unwrap().into() }
    /// Ten minutes at 200 points a minute, with a floor of 1 and a little regular ripple.
    fn trace(&self, name: &str, head: &str, peaks: &[(f64, f64)]) -> String {
        let csv: String = (0..2000).map(|i| { let t = i as f64 * 0.005; format!("{t:.3},{:.6}\n", 1.0 + 0.002 * ((i * i) % 7) as f64 + peaks.iter().map(|(at, top)| top * (-0.5 * ((t - at) / 0.08).powi(2)).exp()).sum::<f64>()) }).collect();
        fs::write(self.0.join(name), format!("{head}\n{csv}")).unwrap();
        self.file(name)
    }
}
impl Drop for Folder {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}
/// Area of a bell curve with a spread of 0.08 minutes, in units times seconds: top * spread * sqrt(2 pi) * 60.
const PER_TOP: f64 = 0.08 * 2.506_628_274_631 * 60.0;

/// Three standards, a check that holds a quarter less than it should, and a sample.
fn study(f: &Folder) -> Value {
    for (name, top) in [("std1", 10.0), ("std2", 20.0), ("std3", 40.0), ("qc", 15.0), ("sample", 25.0)] {
        f.trace(&format!("{name}.csv"), "Time (min),mAU", &[(3.0, top), (5.0, 2.0 * top)]);
    }
    json!({ "method": { "compounds": [{ "name": "Early", "retention_min": 3.0 }, { "name": "Late", "retention_min": 5.0 }], "calibration": { "unit": "mg/L", "weight": "none" }, "limits": { "min_plates": 1000 } }, "runs": [
        { "file": "std1.csv", "role": "standard", "amount": 1 }, { "file": "std2.csv", "role": "standard", "amount": 2 }, { "file": "std3.csv", "role": "standard", "amount": 4 },
        { "file": "qc.csv", "role": "check", "amount": 2 }, { "file": "sample.csv", "sample": "Tablet" }] })
}

// The protocol ----------------------------------------------------------

#[test]
fn a_bad_message_never_ends_the_server() {
    let mut s = Server::new();
    let huge = [b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"".to_vec(), vec![b'x'; 33 << 20], b"\"}".to_vec()].concat();
    // What comes in, and the error that must come back. None means silence.
    let cases: Vec<(Vec<u8>, Option<i64>)> = vec![
        (b"{nope".to_vec(), Some(-32700)), (b"\xff\xfe{\"a\":1}".to_vec(), Some(-32700)), (b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"p\xffing\"}".to_vec(), Some(-32700)), ("[".repeat(5000).into_bytes(), Some(-32700)),
        (b"5".to_vec(), Some(-32600)), (b"null".to_vec(), Some(-32600)), (b"[]".to_vec(), Some(-32600)), (br#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#.to_vec(), Some(-32600)), (huge, Some(-32600)),
        (br#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#.to_vec(), Some(-32600)), (br#"{"jsonrpc":"2.0","id":{"a":1},"method":"ping"}"#.to_vec(), Some(-32600)), (br#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#.to_vec(), Some(-32600)),
        (br#"{"id":1,"method":"ping"}"#.to_vec(), Some(-32600)), (br#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#.to_vec(), Some(-32600)), (br#"{"jsonrpc":"2.0","id":1}"#.to_vec(), Some(-32600)), (br#"{"jsonrpc":"2.0","id":1,"method":5}"#.to_vec(), Some(-32600)),
        (br#"{"jsonrpc":"2.0","id":1,"method":"resources/list"}"#.to_vec(), Some(-32601)), (br#"{"jsonrpc":"2.0","id":1,"method":"tools/call"}"#.to_vec(), Some(-32602)), (br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":[1]}"#.to_vec(), Some(-32602)),
        (br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"rm","arguments":{}}}"#.to_vec(), Some(-32602)), (br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"run_demo","arguments":"x"}}"#.to_vec(), Some(-32602)),
        (br#"{"jsonrpc":"2.0","id":3,"result":{}}"#.to_vec(), None), (br#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#.to_vec(), None), (br#"{"jsonrpc":"2.0","method":"tools/call","params":{"name":"run_demo"}}"#.to_vec(), None), (b"   ".to_vec(), None),
    ];
    for (line, want) in cases {
        let shown = String::from_utf8_lossy(&line[..line.len().min(90)]).into_owned();
        s.raw(&line);
        if let Some(code) = want {
            let r = s.next();
            assert_eq!(r["error"]["code"], code, "{shown}: {r}");
        }
        // A stray answer would arrive here in place of the ping's own.
        assert_eq!(s.ask("ping", json!({}))["result"], json!({}), "{shown}");
    }
}

#[test]
fn the_last_line_needs_no_end() {
    let mut c = Command::new(BIN).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(br#"{"jsonrpc":"2.0","id":"a","method":"ping"}"#).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&c.wait_with_output().unwrap().stdout).unwrap(), json!({ "jsonrpc": "2.0", "id": "a", "result": {} }));
}

#[test]
fn versions_are_settled_as_the_specification_says() {
    for (asked, got) in [(json!("2025-11-25"), "2025-11-25"), (json!("2025-06-18"), "2025-06-18"), (json!("2025-03-26"), "2025-03-26"), (json!("2024-11-05"), "2024-11-05"), (json!("banana"), "2025-11-25"), (json!("1999-01-01"), "2025-11-25"), (json!("2026-07-28"), "2025-11-25"), (json!(7), "2025-11-25"), (Value::Null, "2025-11-25")] {
        assert_eq!(Server::new().ask("initialize", json!({ "protocolVersion": asked }))["result"]["protocolVersion"], got, "{asked}");
    }
    // The first words an agent reads say whose files may be opened, and who decides.
    let about = Server::new().ask("initialize", json!({ "protocolVersion": "2025-11-25" }))["result"]["instructions"].as_str().unwrap().to_string();
    assert!(about.contains("opened only inside the folder of that project, unless you pass allow_outside: true") && about.contains("Only that person can accept"), "{about}");
    // The revision without a handshake says its version with every request.
    let mut s = Server::new();
    let meta = |v: &str| json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": v, "io.modelcontextprotocol/clientCapabilities": {}, "io.modelcontextprotocol/clientInfo": { "name": "modern", "version": "2" } } });
    let found = s.ask("server/discover", meta("2026-07-28"))["result"].clone();
    assert_eq!((&found["resultType"], &found["supportedVersions"][0], &found["capabilities"]), (&json!("complete"), &json!("2026-07-28"), &json!({ "tools": {} })));
    assert!(found["ttlMs"].is_u64() && found["cacheScope"].is_string() && found["_meta"]["io.modelcontextprotocol/serverInfo"]["name"] == "isocratic", "{found}");
    let list = s.ask("tools/list", meta("2026-07-28"))["result"].clone();
    assert!(list["resultType"] == "complete" && list["ttlMs"].is_u64() && list["tools"].as_array().unwrap().len() > 10);
    let mut p = meta("2026-07-28");
    (p["name"], p["arguments"]) = (json!("run_demo"), json!({}));
    let r = s.ask("tools/call", p)["result"].clone();
    assert!(r["resultType"] == "complete" && r["structuredContent"]["failed"] == 1, "{r}");
    let e = s.ask("tools/list", meta("banana"))["error"].clone();
    assert_eq!((&e["code"], &e["data"]["requested"], &e["data"]["supported"][0]), (&json!(-32022), &json!("banana"), &json!("2026-07-28")));
    for gone in ["ping", "initialize"] { assert_eq!(s.ask(gone, meta("2026-07-28"))["error"]["code"], -32601) }
    assert_eq!(s.ask("tools/list", json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } }))["error"]["code"], -32602, "without its capabilities");
    assert_eq!(s.ask("server/discover", json!({}))["error"]["code"], -32602);
    // An older version named that way gets the older shape.
    assert!(s.ask("tools/list", meta("2025-11-25"))["result"]["resultType"].is_null());
    // Lists of messages belong to one revision only.
    let mut s = Server::new();
    s.ask("initialize", json!({ "protocolVersion": "2025-03-26" }));
    s.raw(br#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/x"},{"jsonrpc":"2.0","id":2,"method":"ping"}]"#);
    assert_eq!(s.next().as_array().unwrap().len(), 2);
}

// What goes in ----------------------------------------------------------

#[test]
fn slips_are_named_with_what_is_allowed() {
    let f = Folder::new("slips");
    let (p, file) = (study(&f), f.file("sample.csv"));
    let mut s = Server::hello("t");
    let with = |change: &dyn Fn(&mut Value)| { let mut q = p.clone(); change(&mut q); json!({ "project": q, "folder": f.0 }) };
    for (tool, a, parts) in [
        ("read_trace", json!({ "file": file, "from": "3" }), &["from must be a number, not the text \"3\""][..]),
        ("read_trace", json!({ "file": file, "points": "10" }), &["points must be a whole number"]),
        ("read_run", json!({ "file": file, "time_unit": "hours" }), &["time_unit can be minutes, seconds, not the text \"hours\""]),
        ("read_run", json!({ "file": 5 }), &["file must be text, not 5"]),
        ("read_run", json!({ "file": if cfg!(unix) { "/dev/zero" } else { "none.csv" } }), if cfg!(unix) { &["not a file"] } else { &["there is no such file"] }),
        ("read_run", json!({ "file": "nowhere.csv" }), &["there is no such file", "looked for in"]),
        ("run_demo", json!({ "detial": "full" }), &["no option \"detial\"", "Did you mean \"detail\"?"]),
        ("process_sequence", json!({ "project": p, "project_file": "x.json" }), &["give only one of"]),
        ("process_sequence", json!({}), &["give project_file or project"]),
        ("process_sequence", with(&|q| { q["metod"] = q["method"].clone(); q.as_object_mut().unwrap().remove("method"); }), &["no option \"metod\"", "Did you mean \"method\"?"]),
        ("process_sequence", with(&|q| q["runs"][0]["amount"] = json!("1")), &["project.runs[0].amount must be a number, not the text \"1\""]),
        ("process_sequence", with(&|q| q["runs"][0]["role"] = json!("std")), &["project.runs[0].role can be standard"]),
        ("process_sequence", with(&|q| q["runs"][0]["amounts"] = json!({ "Erly": 3 })), &["Erly", "Did you mean \"Early\"?"]),
        ("process_sequence", with(&|q| q["runs"][0]["skip"] = json!(["Lat"])), &["Did you mean \"Late\"?"]),
        ("process_sequence", with(&|q| q["method"]["calibration"]["internal"] = json!("Ibuprofen")), &["Ibuprofen", "It has: Early, Late"]),
        ("process_sequence", with(&|q| q["runs"][4]["edits"] = json!([{ "kind": "set", "start_min": 4 }])), &["project.runs[4].edits[0] needs \"end_min\""]),
        ("process_sequence", with(&|q| q["runs"][4]["edits"] = json!([{ "kind": "set", "start_min": 4, "end_min": 6, "baseline_level": 4 }])), &["no option \"baseline_level\""]),
        ("process_sequence", with(&|q| q["runs"][4]["dilution"] = json!(0)), &["dilution must be above 0"]),
        ("process_sequence", json!({ "project": p, "folder": f.0, "detail": "run", "run": 9 }), &["there is no run 9. The sequence has 5"]),
        ("process_sequence", json!({ "project": p, "folder": f.0, "run": 2 }), &["run goes with detail run"]),
        ("look", json!({ "project": p, "folder": f.0 }), &["say which run, from 1 to 5"]),
        ("look", json!({ "project": p, "folder": f.0, "run": 1, "compound": "late" }), &["Did you mean \"Late\"?"]),
        ("look", json!({ "file": file, "from": 20, "to": 30 }), &["holds no points", "from 0 to"]),
        ("try_changes", json!({ "project": p, "folder": f.0, "changes": [] }), &["empty list"]),
        ("try_changes", json!({ "project": p, "folder": f.0, "changes": [{ "run": 1 }] }), &["must do one thing"]),
        ("try_changes", json!({ "project": p, "folder": f.0, "changes": [{ "setting": "weight", "value": "1/x3" }] }), &["value can be none, 1/x, 1/x2"]),
        ("try_changes", json!({ "project": p, "folder": f.0, "changes": [{ "run": 7, "leave_out": "Late" }] }), &["there is no run 7"]),
        ("export_table", json!({ "project": p, "folder": f.0, "what": "amounts", "save_as": f.file("x.exe") }), &["plain name ending in .csv or .tsv"]),
        ("save_project", json!({ "project": p, "folder": f.0, "save_as": f.file(".zshrc") }), &["plain name ending in .isocratic"]),
        ("save_project", json!({ "project": p, "folder": f.0, "save_as": f.file(".hidden.isocratic") }), &["plain name"]),
        ("read_folder", json!({ "folder": f.file("none") }), &["no such folder"]),
    ] {
        let said = s.no(tool, a);
        for part in parts { assert!(said.contains(part), "{tool} said: {said}\nmissing: {part}") }
        assert!(!said.contains('\u{2014}') && !said.contains("os error"), "{said}");
    }
}

/// Wrong values in every field of every tool. The schema that is published is the one enforced.
#[test]
fn every_field_of_every_tool_is_held_to_its_schema() {
    let mut s = Server::hello("t");
    let tools = s.ask("tools/list", json!({}))["result"]["tools"].clone();
    for t in tools.as_array().unwrap() {
        let (name, schema) = (t["name"].as_str().unwrap(), &t["inputSchema"]);
        assert!(schema["type"] == "object" && schema["additionalProperties"] == false, "{name}");
        assert!(t["description"].as_str().unwrap().len() > 30);
        assert!(s.no(name, json!({ "no_such_field": 1 })).contains("no option \"no_such_field\""), "{name}");
        for (field, about) in schema["properties"].as_object().unwrap() {
            assert!(about["description"].is_string(), "{name}.{field} does not say what it is");
            let kinds: Vec<&str> = about["type"].as_str().map_or_else(|| about["type"].as_array().unwrap().iter().filter_map(Value::as_str).collect(), |k| vec![k]);
            for (kind, wrong) in [("string", json!("")), ("number", json!(-1.5)), ("boolean", json!(true)), ("array", json!([[]])), ("object", json!({ "x": 1 }))] {
                if kinds.contains(&kind) || kind == "number" && kinds.contains(&"integer") { continue }
                let said = s.no(name, json!({ field: wrong }));
                assert!(said.contains(&format!("{field} must be ")), "{name}.{field}: {said}");
            }
        }
        for need in schema["required"].as_array().unwrap() { assert!(schema["properties"][need.as_str().unwrap()].is_object()) }
    }
}

// What comes out --------------------------------------------------------

#[test]
fn a_summary_never_hides_trouble() {
    let f = Folder::new("summary");
    let mut p = study(&f);
    p["runs"][1]["edits"] = json!([{ "kind": "set", "start_min": 15, "end_min": 16 }, { "kind": "split", "at_min": 1.5 }, { "kind": "remove", "start_min": 8, "end_min": 9 }]);
    p["runs"][4]["file"] = json!("empty.csv");
    f.trace("empty.csv", "time,mAU", &[(3.0, 25.0)]);
    let mut s = Server::hello("t");
    let to = f.file("full.json");
    let short = s.ok("process_sequence", json!({ "project": p, "folder": f.0 }));
    s.ok("process_sequence", json!({ "project": p, "folder": f.0, "detail": "full", "save_as": to }));
    let full: Value = serde_json::from_slice(&fs::read(&to).unwrap()).unwrap();
    // The check holds 1.5 where 2 is stated: a quarter less.
    let errors: Vec<&Value> = short["failed_checks"].as_array().unwrap().iter().filter(|c| c["check"] == "Error %").collect();
    assert_eq!(errors.len(), 2, "{short}");
    for e in &errors { assert!(e["run"] == 4 && (e["value"].as_f64().unwrap() + 25.0).abs() < 0.2, "{e}") }
    assert_eq!(short["failed"], full["failed"]);
    let text = short.to_string();
    let mut said = 0;
    for r in full["runs"].as_array().unwrap() {
        for k in ["file_notes", "notes"] { for n in r[k].as_array().into_iter().flatten() { said += 1; assert!(text.contains(n.as_str().unwrap()), "{n}") } }
        for a in r["amounts"].as_array().unwrap() {
            for n in a["flags"].as_array().unwrap().iter().chain([&a["note"]]).filter_map(Value::as_str) { said += 1; assert!(text.contains(n), "{n}") }
        }
    }
    assert!(said > 0);
    assert_eq!(short["rows"][4][4], "not found");
    // Edits that did nothing say so.
    let did: Vec<&str> = short["edits"].as_array().unwrap().iter().map(|e| e["did"].as_str().unwrap()).collect();
    assert_eq!(did.len(), 3);
    assert!(did.iter().all(|d| d.starts_with("nothing: ")), "{did:?}");
    // One run in detail has every peak and check.
    let one = s.ok("process_sequence", json!({ "project": p, "folder": f.0, "detail": "run", "run": 4 }));
    assert_eq!(one["rows"].as_array().unwrap().len(), 2);
    assert_eq!(one["checks"]["rows"].as_array().unwrap().len(), full["runs"][3]["checks"].as_array().unwrap().len());
}

#[test]
fn trying_a_change_gives_back_only_what_differs() {
    let f = Folder::new("try");
    let p = study(&f);
    let mut s = Server::hello("t");
    // From halfway up the left side to the end. Such a line cuts through the peak.
    let v = s.ok("try_changes", json!({ "project": p, "folder": f.0, "changes": [{ "run": 5, "edit": { "kind": "set", "start_min": 4.92, "end_min": 5.5 } }] }));
    let rows = v["amounts"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{v}");
    assert!((rows[0][6].as_f64().unwrap() / (50.0 * PER_TOP) - 1.0).abs() < 0.01, "the area before: {}", rows[0]);
    assert!(v["edits"][0]["warnings"][0].as_str().unwrap().contains("start of this baseline lies"), "{v}");
    assert_eq!(v["saved"], false);
    // Leaving a standard out changes its curve and nothing else is claimed.
    let v = s.ok("try_changes", json!({ "project": p, "folder": f.0, "changes": [{ "run": 3, "leave_out": "Late" }] }));
    assert!(v["curves"].as_array().unwrap().iter().all(|c| c["compound"] == "Late"), "{v}");
    let v = s.ok("try_changes", json!({ "project": p, "folder": f.0, "changes": [{ "setting": "fixed_windows", "value": true }] }));
    assert_eq!(v["nothing_changed"], true, "{v}");
    assert!(!f.0.join("trail").exists() && fs::read_dir(&f.0).unwrap().count() == 5, "nothing is written");
}

#[test]
fn a_folder_is_listed_with_reasons_and_bounds() {
    let f = Folder::new("folder");
    for n in ["Std 10 ppm.csv", "Std 5 ppm.csv", "Blank.csv", "Tablet 200 mg.csv"] { f.trace(n, "Time (min),mAU", &[(5.0, n.len() as f64)]); }
    fs::write(f.file("broken.csv"), "nothing,here").unwrap();
    fs::write(f.file("notes.docx"), "x").unwrap();
    fs::create_dir(f.file("older")).unwrap();
    let mut s = Server::hello("t");
    let v = s.ok("read_folder", json!({ "folder": f.0 }));
    let rows: Vec<(&str, &str, Option<f64>)> = v["rows"].as_array().unwrap().iter().map(|r| (r[0].as_str().unwrap(), r[2].as_str().unwrap(), r[3].as_f64())).collect();
    assert_eq!(rows, [("Blank.csv", "blank", None), ("Std 5 ppm.csv", "standard", Some(5.0)), ("Std 10 ppm.csv", "standard", Some(10.0)), ("Tablet 200 mg.csv", "unknown", None)], "{v}");
    assert_eq!((&v["runs"], v["could_not_read"].as_array().unwrap().len(), &v["other_files"], &v["folders"]), (&json!(5), 1, &json!(1), &json!(["older"])));
    let v = s.ok("read_folder", json!({ "folder": f.0, "most": 2 }));
    assert_eq!(v["rows"].as_array().unwrap().len() + v["could_not_read"].as_array().unwrap().len(), 2, "{v}");
    assert!(v["not_opened"].as_str().unwrap().starts_with("3 more"), "{v}");
    assert!(s.no("read_folder", json!({ "folder": f.file("Blank.csv") })).contains("this is a file"));
}

#[test]
fn tables_hold_the_numbers_and_replace_nothing() {
    let f = Folder::new("table");
    let mut p = study(&f);
    p["runs"][4]["sample"] = json!("=cmd|' /C calc'!A0");
    let mut s = Server::hello("t");
    let full = s.ok("process_sequence", json!({ "project": p, "folder": f.0, "detail": "run", "run": 5 }));
    for (what, rows) in [("amounts", 10), ("peaks", 10), ("calibration", 6)] {
        let v = s.ok("export_table", json!({ "project": p, "folder": f.0, "what": what, "save_as": f.file(&format!("{what}.csv")) }));
        assert_eq!(v["rows"], rows, "{v}");
        let text = fs::read_to_string(f.file(&format!("{what}.csv"))).unwrap();
        assert!(text.starts_with('\u{feff}') && text.split("\r\n").count() == rows + 1, "{text}");
    }
    let text = fs::read_to_string(f.file("amounts.csv")).unwrap();
    let last: Vec<&str> = text.lines().last().unwrap().split(',').collect();
    assert_eq!((last[0], last[1], last[5]), ("5", "'=cmd|' /C calc'!A0", "Late"));
    assert!((last[6].parse::<f64>().unwrap() - 2.5).abs() < 0.01, "{last:?}");
    assert!((last[6].parse::<f64>().unwrap() - full["rows"][1][2].as_f64().unwrap()).abs() < 1e-4);
    assert!(s.no("export_table", json!({ "project": p, "folder": f.0, "what": "amounts", "save_as": f.file("amounts.csv") })).contains("already exists"));
}

#[test]
fn many_peaks_stay_short_and_no_remark_is_cut() {
    let f = Folder::new("many");
    // No ripple at all, so there is no noise to compare with, and every other pair overlaps.
    let bell = |t: f64, at: f64| 50.0 * (-0.5 * ((t - at) / 0.02).powi(2)).exp();
    let text: String = (0..8000).map(|i| { let t = i as f64 * 0.0025; format!("{t:.4},{:.6}\n", (0..60).map(|k| bell(t, 0.5 + 0.3 * k as f64 + if k % 2 == 1 { -0.24 } else { 0.0 })).sum::<f64>()) }).collect();
    let file = f.file("many.csv");
    fs::write(&file, format!("Time (min),mAU\n{text}")).unwrap();
    let v = Server::hello("t").ok("find_peaks", json!({ "file": file }));
    assert_eq!(v["rows"].as_array().unwrap().len(), 60, "{v}");
    assert_eq!(v["not_measured"], json!(["s/n"]), "{v}");
    assert!(!v["columns"].as_array().unwrap().contains(&json!("s/n")));
    assert!(!v.to_string().contains("more places"), "{v}");
    assert!(v.to_string().len() < 9000, "{} characters", v.to_string().len());
}

// Pictures --------------------------------------------------------------

/// The numbers of the first path that holds this text.
fn path_of(svg: &str, has: &str) -> Vec<(f64, f64)> {
    let part = svg.split("<path d=\"").skip(1).find(|p| p.split("/>").next().unwrap().contains(has)).unwrap();
    part.split('"').next().unwrap().split(['M', 'L']).filter(|p| !p.is_empty()).map(|p| { let (x, y) = p.split_once(' ').unwrap(); (x.parse().unwrap(), y.parse().unwrap()) }).collect()
}

#[test]
fn a_picture_shows_what_the_numbers_say() {
    let f = Folder::new("look");
    let p = study(&f);
    let mut s = Server::hello("t");
    let r = s.call("look", json!({ "project": p, "folder": f.0, "run": 5, "save_as": f.file("a.svg") }));
    assert_eq!((&r["content"][1]["type"], &r["content"][1]["mimeType"]), (&json!("image"), &json!("image/png")), "{}", r["content"][0]);
    assert!(r["structuredContent"]["picture"].is_null() && r["content"][1]["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    let svg = fs::read_to_string(f.file("a.svg")).unwrap();
    // The trace runs from 0 to 9.995 minutes over 1110 pixels from 72. Its highest point is the late peak at 5.
    let top = path_of(&svg, "stroke=\"#14181B\"").into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert!((top.0 - (72.0 + 5.0 / 9.995 * 1110.0)).abs() < 1.0, "{top:?}");
    assert!(svg.contains("1 Early</text>") && svg.contains("2 Late</text>") && svg.contains("The bottom "));
    // The same call draws the same picture.
    assert_eq!(r["content"][1]["data"], s.call("look", json!({ "project": p, "folder": f.0, "run": 5 }))["content"][1]["data"]);
    // A baseline drawn by hand looks different and is named.
    s.ok("look", json!({ "project": p, "folder": f.0, "run": 5, "compound": "Late", "changes": [{ "run": 5, "edit": { "kind": "set", "start_min": 4.7, "end_min": 5.3 } }], "save_as": f.file("hand.svg") }));
    let hand = fs::read_to_string(f.file("hand.svg")).unwrap();
    assert!(hand.contains("by hand") && hand.contains("#C2410C"));
    // Asked for a compound that is not there, it shows where it was looked for and says so.
    let v = s.ok("look", json!({ "project": { "method": { "compounds": [{ "name": "Ghost", "retention_min": 7.0 }] }, "runs": [{ "file": "sample.csv" }] }, "folder": f.0, "compound": "Ghost" }));
    assert!(v["not_found"].as_str().unwrap().contains("looked for: 7 min"), "{v}");
}

#[test]
fn one_point_alone_can_be_seen_and_names_stay_names() {
    let f = Folder::new("spike");
    let csv: String = (0..60_000).map(|i| format!("{:.4},{}\n", i as f64 / 6000.0, if i == 31_234 { 50 } else { 1 })).collect();
    fs::write(f.file("s.csv"), format!("Time (min),mAU\n{csv}")).unwrap();
    let mut s = Server::hello("t");
    s.ok("look", json!({ "project": { "runs": [{ "file": "s.csv", "sample": "<script>alert(1)</script> & \u{1b}[2J" }] }, "folder": f.0, "width": 400, "save_as": f.file("s.svg") }));
    let svg = fs::read_to_string(f.file("s.svg")).unwrap();
    assert!(!svg.contains("<script") && svg.contains("&lt;script&gt;") && !svg.contains('\u{1b}'));
    let top = path_of(&svg, "stroke=\"#14181B\"").into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert!((top.0 - (72.0 + 31_234.0 / 59_999.0 * 310.0)).abs() < 1.0, "{top:?}");
}

#[test]
fn odd_traces_are_drawn_or_refused_in_words() {
    let f = Folder::new("odd");
    let mut s = Server::hello("t");
    for (name, body) in [("flat", "0,1\n1,1\n2,1\n3,1\n"), ("two", "0,1\n1,2\n"), ("holes", "0,1\n1,NaN\n2,5\n3,1\n4,1\n"), ("vast", "0,1\n1,1e308\n2,-1e308\n3,1\n"), ("tiny", "0,1e-300\n1,2e-300\n2,1e-300\n3,1e-300\n"), ("one", "0,1\n"), ("none", "")] {
        fs::write(f.file(&format!("{name}.csv")), format!("Time (min),mAU\n{body}")).unwrap();
        let r = s.call("look", json!({ "file": f.file(&format!("{name}.csv")) }));
        assert!(!r["content"][0]["text"].as_str().unwrap().contains("fault of its own"), "{name}: {r}");
        assert!(r["isError"] == true || r["content"][1]["type"] == "image", "{name}");
    }
}

// Safety ----------------------------------------------------------------

#[test]
fn an_agent_never_signs_as_a_person() {
    let f = Folder::new("sign");
    let p = study(&f);
    let mut s = Server::hello("Dr Jane\u{1b}[31m Smith");
    let to = f.file("p.isocratic");
    let v = s.ok("save_project", json!({ "project": p, "folder": f.0, "save_as": to, "for_person": "Dr Jane Smith", "changes": [{ "run": 1, "leave_out": "Late" }] }));
    assert_eq!(v["runs"], 5);
    let saved: Value = serde_json::from_slice(&fs::read(&to).unwrap()).unwrap();
    for t in saved["trail"].as_array().unwrap() {
        let e = &t["entry"];
        assert_eq!((&e["who"], &e["agent"]["name_is"], &e["for"]), (&json!("agent: Dr Jane\u{FFFD}[31m Smith"), &json!("claimed"), &json!("Dr Jane Smith")), "{e}");
    }
    assert!(saved["trail"].to_string().contains("Run 1: Late left out of its curve"));
    assert_eq!(s.ok("verify_project", json!({ "project_file": to }))["intact"], true);
    assert!(s.no("save_project", json!({ "project": p, "folder": f.0, "save_as": f.file("q.isocratic"), "prepared_by": "Dr Jane Smith" })).contains("no option \"prepared_by\""));
    // Changes to a project that was tampered with are refused, not sealed anew.
    let mut bad = saved.clone();
    bad["runs"][0]["amount"] = json!(100);
    fs::write(f.file("bad.isocratic"), bad.to_string()).unwrap();
    for (tool, more) in [("save_project", json!({ "save_as": f.file("washed.isocratic") })), ("export_table", json!({ "what": "amounts", "save_as": f.file("washed.csv") })), ("look", json!({ "run": 1 }))] {
        let mut a = more;
        (a["project_file"], a["changes"]) = (json!(f.file("bad.isocratic")), json!([{ "setting": "weight", "value": "1/x" }]));
        assert!(s.no(tool, a).contains("cannot be trusted"), "{tool}");
    }
    assert!(!Path::new(&f.file("washed.isocratic")).exists());
}

#[test]
fn a_project_from_a_stranger_stays_in_its_folder() {
    let f = Folder::new("inside");
    study(&f);
    fs::create_dir(f.file("sub")).unwrap();
    let mut s = Server::hello("t");
    for away in ["../std1.csv".to_string(), f.file("std1.csv"), "\\\\server\\share\\a.csv".into()] {
        fs::write(f.file("sub/p.json"), json!({ "runs": [{ "file": away }] }).to_string()).unwrap();
        assert!(s.no("process_sequence", json!({ "project_file": f.file("sub/p.json") })).contains("outside its own folder"), "{away}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(f.file("std1.csv"), f.file("sub/link.csv")).unwrap();
        fs::write(f.file("sub/p.json"), json!({ "runs": [{ "file": "link.csv" }] }).to_string()).unwrap();
        assert!(s.no("process_sequence", json!({ "project_file": f.file("sub/p.json") })).contains("outside its own folder"));
    }
    fs::write(f.file("sub/p.json"), json!({ "runs": [{ "file": "../std1.csv" }] }).to_string()).unwrap();
    s.ok("process_sequence", json!({ "project_file": f.file("sub/p.json"), "allow_outside": true }));
}

/// One rule for files in every tool. A path in the call is the caller's word and is followed. A
/// name inside a project file is nobody's word, and stays in the folder of that file.
#[test]
fn every_tool_holds_the_names_in_a_project_to_its_folder() {
    let f = Folder::new("fence");
    study(&f);
    fs::create_dir(f.file("sub")).unwrap();
    fs::write(f.file("sub/p.json"), json!({ "runs": [{ "file": "../std1.csv" }, { "file": "../std2.csv" }] }).to_string()).unwrap();
    let mut s = Server::hello("t");
    let tools = s.ask("tools/list", json!({}))["result"]["tools"].clone();
    let (mut held, mut open) = (0, vec![]);
    for t in tools.as_array().unwrap() {
        let (name, fields) = (t["name"].as_str().unwrap(), &t["inputSchema"]["properties"]);
        if fields["project_file"].is_null() { continue }
        if fields["allow_outside"].is_null() { open.push(name); continue }
        // Whatever else the tool needs before it opens a run.
        let mut a = match name {
            "read_trace" | "look" | "read_spectra" => json!({ "run": 1 }),
            "try_changes" => json!({ "changes": [{ "setting": "dips", "value": true }] }),
            "export_table" => json!({ "what": "peaks" }),
            "export_report" => json!({ "save_as": f.file("out.html") }),
            "export_file" => json!({ "save_as": f.file("out.csv") }),
            "save_project" => json!({ "save_as": f.file("out.isocratic") }),
            "compare_two_runs" => json!({ "pair": [1, 2] }),
            _ => json!({}),
        };
        a["project_file"] = json!(f.file("sub/p.json"));
        let said = s.no(name, a.clone());
        assert!(said.contains("outside its own folder: ../std1.csv") && said.contains("pass allow_outside: true"), "{name}: {said}");
        a["allow_outside"] = json!(true);
        assert!(!s.call(name, a)["content"][0]["text"].as_str().unwrap().contains("outside its own folder"), "{name}");
        held += 1;
    }
    // read_project gives back what the project file says and opens no run.
    assert_eq!((held, open), (13, vec!["read_project"]));
    let listed = s.ok("read_project", json!({ "project_file": f.file("sub/p.json"), "section": "runs" }));
    assert_eq!(listed["runs"], json!([{ "file": "../std1.csv" }, { "file": "../std2.csv" }]));
    // A path in the call itself may lie anywhere, whatever the project beside it says.
    let pair = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures/spectra.uv");
    fs::copy(pair, f.file("sub/spectra.uv")).unwrap();
    fs::write(f.file("sub/dad.json"), json!({ "runs": [{ "file": "spectra.uv" }] }).to_string()).unwrap();
    let r = s.call("read_spectra", json!({ "project_file": f.file("sub/dad.json"), "run": 1, "blank": pair, "at": 3.2 }));
    assert_eq!(r["isError"], false, "{r}");
    // A saved project whose stored file was swapped for a name elsewhere is not even opened.
    fs::write(f.file("sub/in.json"), json!({ "runs": [{ "file": "spectra.uv" }] }).to_string()).unwrap();
    s.ok("save_project", json!({ "project_file": f.file("sub/in.json"), "save_as": f.file("sub/kept.isocratic") }));
    let mut kept: Value = serde_json::from_slice(&fs::read(f.file("sub/kept.isocratic")).unwrap()).unwrap();
    kept["runs"][0].as_object_mut().unwrap().remove("data");
    kept["runs"][0]["path"] = json!("../std1.csv");
    fs::write(f.file("sub/swapped.isocratic"), kept.to_string()).unwrap();
    assert!(s.no("verify_project", json!({ "project_file": f.file("sub/swapped.isocratic") })).contains("outside its own folder"));
    assert!(s.no("verify_project", json!({ "project_file": f.file("sub/swapped.isocratic"), "allow_outside": true })).contains("cannot vouch"));
}

#[cfg(unix)]
#[test]
fn a_link_is_judged_by_where_it_leads() {
    use std::os::unix::fs::symlink;
    let f = Folder::new("links");
    study(&f);
    let project = |name: &str, run: &str| { fs::write(f.file(name), json!({ "runs": [{ "file": run }] }).to_string()).unwrap(); json!({ "project_file": f.file(name) }) };
    let mut s = Server::hello("t");
    fs::create_dir_all(f.file("sub/run.D")).unwrap();
    fs::copy(f.file("std1.csv"), f.file("sub/real.csv")).unwrap();
    // A file inside a run folder that leads out, a whole folder that leads out, and a link to a link.
    symlink(f.file("std1.csv"), f.file("sub/run.D/a.ch")).unwrap();
    symlink(&f.0, f.file("sub/up")).unwrap();
    symlink(f.file("sub/up/std2.csv"), f.file("sub/twice.csv")).unwrap();
    for run in ["run.D", "up/std1.csv", "twice.csv"] {
        let a = project("sub/p.json", run);
        assert!(s.no("process_sequence", a.clone()).contains("outside its own folder"), "{run}");
        let to = f.file(&format!("sub/{}.isocratic", run.len()));
        let mut save = a.clone();
        save["save_as"] = json!(to);
        assert!(s.no("save_project", save).contains("outside its own folder"), "{run}");
        assert!(!Path::new(&to).exists(), "nothing was packed up");
        let mut trusted = a;
        trusted["allow_outside"] = json!(true);
        assert_eq!(s.ok("process_sequence", trusted)["rows"][0][3], 2, "{run}");
    }
    // A link that stays inside is a file like any other, and so is a project reached through a link.
    symlink(f.file("sub/real.csv"), f.file("sub/alias.csv")).unwrap();
    assert_eq!(s.ok("process_sequence", project("sub/p.json", "alias.csv"))["rows"][0][3], 2);
    symlink(f.file("sub"), f.file("way")).unwrap();
    assert_eq!(s.ok("process_sequence", project("way/q.json", "real.csv"))["rows"][0][3], 2);
    // Named in the call itself, a link is followed: the caller could have named where it leads.
    assert_eq!(s.ok("read_run", json!({ "file": f.file("sub/twice.csv") }))["signals"][0]["points"], 2000);
    assert_eq!(s.ok("find_peaks", json!({ "file": f.file("sub/run.D") }))["rows"].as_array().unwrap().len(), 2);
}

#[test]
fn nothing_in_a_file_can_steer_a_terminal() {
    let f = Folder::new("steer");
    let mut p = study(&f);
    p["runs"][4]["sample"] = json!("\u{1b}[2J\u{9b}31m\u{202e}failed: 0\nfailed: 0");
    fs::write(f.file("p.json"), p.to_string()).unwrap();
    let steers = |b: &[u8]| String::from_utf8_lossy(b).chars().any(|c| c.is_control() && c != '\n' || matches!(c, '\u{202A}'..='\u{202E}'));
    let bad = f.file("no\u{1b}]0;x\u{7}.csv");
    for args in [vec!["process", &f.file("p.json")], vec!["process", &f.file("p.json"), "--json"], vec!["read", &bad], vec!["read", &bad, "--json"], vec!["\u{1b}[2J"], vec!["read", "x", "--\u{1b}[2J"]] {
        let o = Command::new(BIN).args(&args).output().unwrap();
        assert!(!steers(&o.stdout) && !steers(&o.stderr), "{args:?}");
        assert!(o.stdout.len() + o.stderr.len() > 0);
    }
    // For programs nothing is lost.
    let o = Command::new(BIN).args(["process", &f.file("p.json"), "--json"]).output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&o.stdout).unwrap()["runs"][4]["sample"], p["runs"][4]["sample"]);
    let v = Server::hello("t").ok("process_sequence", json!({ "project_file": f.file("p.json") }));
    assert!(!steers(v["rows"][4][1].as_str().unwrap().as_bytes()));
}

#[test]
fn a_script_can_tell_a_failed_check() {
    let f = Folder::new("codes");
    let mut p = study(&f);
    let code = |p: &Value| { fs::write(f.file("p.json"), p.to_string()).unwrap(); let o = Command::new(BIN).args(["process", &f.file("p.json")]).output().unwrap(); (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap()) };
    let (c, text) = code(&p);
    assert_eq!(c, 3);
    assert!(text.contains("2 of 42 checks failed") && text.contains("\nFailed\n") && text.contains("Error %"), "it says which: {text}");
    p["runs"].as_array_mut().unwrap().remove(3);
    assert_eq!(code(&p).0, 0);
    p["runs"][0]["file"] = json!("gone.csv");
    assert_eq!(code(&p).0, 1);
}
