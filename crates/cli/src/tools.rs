//! Every tool an agent can call: its name, what it is for, what it takes and what runs it. One more
//! entry in `TOOLS` adds a tool. `run` gets arguments that already fit the schema. A field called
//! `picture` in its answer holds a PNG as base64 and is sent as an image.
use crate::{brief, changes, explain, export, folder, live, look, plan, schema::*, spectra, together, two, session::{may_write, outward, write_new, Session}, table};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    /// The fields it takes, as JSON Schema.
    pub takes: fn() -> Value,
    pub needs: &'static [&'static str],
    /// Whether it writes a file or changes what is on a screen, if only when asked to with save_as.
    /// Programs may run the others without asking the person.
    pub acts: bool,
    pub run: fn(&mut Session, &Value) -> Result<Value, String>,
}

pub const TOOLS: &[Tool] = &[
    Tool { name: "read_folder", about: "List the runs in a folder, with the sample, signals and length of each, and a proposed role and amount read from its name, with the reason. Proposals are guesses: check them. Start here with a folder. Subfolders are named, not opened.", takes: || json!({ "folder": text("The folder"), "most": { "type": "integer", "minimum": 1, "maximum": 500, "description": "Most runs to open. Default 100" } }), needs: &["folder"], acts: false, run: folder::read },
    Tool { name: "read_run", about: "What one file holds: sample, detector signals, range, SHA-256, fraction marks and anything that had to be assumed. A file with several injections gives their list. Start here with an unknown file.", takes: || json!({ "file": text("Path to one run: .cdf, .ch, .uv, .dx, .lcd, .gcd, .cmbx, .prm, .csv, .txt, .asc, .xlsx, a UNICORN .zip, or a .D, .raw, .rslt or .sirslt folder"), "time_unit": time_unit(), "injection": injection() }), needs: &["file"], acts: false, run: |s, a| s.open(word(a, "file")) },
    Tool { name: "find_peaks", about: "Find and measure the peaks in one run: retention, height, area, plates, tailing, resolution, signal to noise. Read the remarks before trusting an area.", takes: find_peaks_takes, needs: &["file"], acts: true, run: find_peaks },
    Tool { name: "read_spectra", about: spectra::ABOUT, takes: spectra::takes, needs: &[], acts: false, run: |s, a| spectra::read(s, word(a, "file"), a) },
    Tool { name: "read_trace", about: "The trace as [minutes, signal] pairs, or [ml, signal] when measured_in says so, thinned so that no peak vanishes. To judge a baseline, look is better and shorter.", takes: || json!({ "file": file(), "project_file": project_file(), "run": run(), "allow_outside": allow_outside(), "signal": signal(), "time_unit": time_unit(), "injection": injection(), "from": number("Start, in minutes"), "to": number("End, in minutes"), "points": { "type": "integer", "minimum": 10, "maximum": 2000, "description": "About how many. Default 400" } }), needs: &[], acts: false, run: |s, a| s.sketch(word(a, "file"), a) },
    Tool { name: "process_sequence", about: "Work a whole sequence through: peaks, a calibration curve per compound, amounts, repeats and checks. Give project, project_file, or a folder to begin with. Saved once with save_project, a sequence need not be sent again. The summary holds every failed check and remark. Pass them on with the numbers.", takes: || with(json!({ "project": project() }), &[detail(true), json!({ "run": run() })]), needs: &[], acts: true, run: process_sequence },
    Tool { name: "try_changes", about: "Try hand edits, other settings or other time windows on a sequence or one file, and get back only what differs, before and after. Saves nothing.", takes: || with(json!({ "file": file(), "signal": signal(), "time_unit": time_unit(), "injection": injection(), "changes": changes() }), &[]), needs: &["changes"], acts: false, run: try_changes },
    Tool { name: "look", about: "A picture of a run, a stretch of it or one peak, with its baselines: above at full height, below only the bottom, where small peaks and wrong baselines show. Judge shapes from the picture, take numbers from the text.", takes: look_takes, needs: &[], acts: true, run: look::tool },
    Tool { name: "export_table", about: "Read amounts, peaks, checks or calibration, or save all rows as a new .csv or .tsv file.", takes: || with(json!({ "what": one_of(&table::KINDS, "Which table"), "save_as": to_file("ending in .csv or .tsv"), "start": {"type":"integer","minimum":1,"description":"First row to return without save_as, from 1"}, "most": {"type":"integer","minimum":1,"maximum":100,"description":"Rows to return without save_as, default 20"}, "changes": same_changes() }), &[]), needs: &["what"], acts: true, run: export_table },
    Tool { name: "export_report", about: "Write a printable, offline HTML report with checks, amounts, calibration, peaks, method and chromatograms. Use Print to save as PDF.", takes: || with(json!({ "save_as": to_file("ending in .html"), "charts": yes("Include a chromatogram for each run. Default true"), "changes": same_changes() }), &[]), needs: &["save_as"], acts: true, run: crate::report::save },
    Tool { name: "export_file", about: "Write results for other programs. The ending of save_as says what it becomes: .xlsx (a workbook with live formulas), .csv (one row per run and compound) or .cdf (AIA/ANDI for chromatography software, one numbered file per run).", takes: || with(json!({ "file": file(), "signal": signal(), "time_unit": time_unit(), "injection": injection(), "save_as": to_file("ending in .xlsx, .csv or .cdf") }), &[]), needs: &["save_as"], acts: true, run: export_file },
    Tool { name: "save_project", about: "Write a sequence to a new .isocratic file with every source file inside and a sealed audit trail, for a person to open, check and correct in the app. The trail says that an agent made it.", takes: || with(json!({ "save_as": to_file("ending in .isocratic"), "for_person": { "type": "string", "maxLength": 100, "description": "Who asked for it. Written beside your name, never in place of it" }, "changes": same_changes() }), &[]), needs: &["save_as"], acts: true, run: save_project },
    Tool { name: "explain_result", about: explain::ABOUT, takes: || with(explain::takes(), &[]), needs: &[], acts: false, run: explain::tool },
    Tool { name: "compare_runs", about: "Many runs of one method side by side: lined up, peaks matched without names, and which runs differ from the rest, and where. A run that agrees shows no difference, which does not prove it is the same sample. Nothing is judged by fewer than five reference runs.", takes: together::takes, needs: &[], acts: false, run: together::compare_runs },
    Tool { name: "compare_two_runs", about: two::ABOUT, takes: two::takes, needs: &[], acts: false, run: two::tool },
    Tool { name: "plan_gradient", about: plan::ABOUT, takes: plan::takes, needs: &["dead_min", "dwell_min", "runs"], acts: false, run: plan::tool },
    Tool { name: "compare_with_instrument", about: "Our peaks beside the peak table the instrument software saved with the run. on_their_baseline_percent near zero means the arithmetic agrees, and any other difference is where the baseline goes.", takes: compare_takes, needs: &["file"], acts: false, run: |s, a| { let v = s.compare(word(a, "file"), a)?; Ok(brief::instrument(&v)) } },
    Tool { name: "read_project", about: "Read the method, run settings or audit trail without the embedded files. Use verify_project to check the source files.", takes: || json!({ "project_file": project_file(), "section": one_of(&["method", "runs", "trail"], "Default method"), "start": {"type":"integer","minimum":1,"description":"First run or trail entry, from 1"}, "most": {"type":"integer","minimum":1,"maximum":100,"description":"Page length, default 20"} }), needs: &["project_file"], acts: false, run: read_project },
    Tool { name: "verify_project", about: "Was a saved project or a file in it changed outside Isocratic? Checks the audit trail, method, amounts, edits and every file's fingerprint.", takes: || json!({ "project_file": text("Path to a saved .isocratic file"), "allow_outside": allow_outside() }), needs: &["project_file"], acts: false, run: verify_project },
    Tool { name: "run_demo", about: "Work the built-in example coffee and tea sequence through, to learn the shape of an answer. One check fails on purpose.", takes: || with_detail(json!({ "run": run() }), true), needs: &[], acts: true, run: |s, a| { let v = s.demo()?; answer(&v, a, "mg/L") } },
    // The window a person has open in the Mac app. There is no tool that accepts a proposal.
    Tool { name: "app_status", about: "What is open in the person's Isocratic window: project, run, view, selected peak, checks. Works only while the person lets agents in.", takes: || live::takes(json!({})), needs: &[], acts: false, run: |s, a| live::ask(s, "status", a) },
    Tool { name: "app_show", about: "Turn the person's window to a page, run, peak or stretch of time. While the person is working it only leaves an offer to look.", takes: || live::takes(json!({ "page": one_of(&live::PAGES, "Page"), "run": run(), "compound": text("Compound to select"), "peak": { "type": "integer", "minimum": 1, "description": "Peak to select, counted from 1" }, "from": number("Start of the view, in minutes"), "to": number("End of the view, in minutes") })), needs: &[], acts: true, run: |s, a| live::ask(s, "show", a) },
    Tool { name: "app_look", about: "What the person sees now, as data and as a picture drawn from the same view.", takes: || live::takes(json!({})), needs: &[], acts: false, run: |s, a| live::ask(s, "look", a) },
    Tool { name: "app_propose", about: "Suggest changes to the open sequence. The person sees before and after on a card and accepts or refuses. Nothing changes until they do, and no tool can accept.", takes: || live::takes(json!({ "state": text("state from app_status, so that the suggestion fits what is open"), "reason": { "type": "string", "minLength": 1, "maxLength": 300, "description": "Why, for the person" }, "changes": same_changes() })), needs: &["state", "reason", "changes"], acts: true, run: |s, a| { check(&a["changes"], &changes(), "changes")?; live::ask(s, "propose", a) } },
    Tool { name: "app_proposal", about: "What became of a suggestion: waiting, accepted, refused, stale or withdrawn, with the person's note.", takes: || live::takes(json!({ "proposal": text("From app_propose"), "withdraw": yes("Take it back") })), needs: &["proposal"], acts: true, run: |s, a| live::ask(s, "proposal", a) },
];

/// Both transports use exactly the tools advertised by tools/list. Start
/// fresh for each call and never treat a tool's file path as protocol input.
pub fn invoke(tool: &Tool, args: &Value, who: crate::session::Agent, watch: Option<crate::session::Watch>) -> Result<Value, String> {
    check_call(args, &object((tool.takes)(), tool.needs), tool.name)?;
    let mut s = Session { agent: Some(who), time_unit: args["time_unit"].clone(), injection: args["injection"].clone(), watch, ..Session::default() };
    let mut v = (tool.run)(&mut s, args)?;
    if !s.guessed.is_null() && v.is_object() { v["runs_from_names"] = s.guessed.take() }
    Ok(v)
}

/// Inspect a sealed project's settings without returning its embedded traces.
/// A page of run records or audit entries is counted from 1.
fn read_project(s: &mut Session, a: &Value) -> Result<Value, String> {
    let p = s.project(word(a, "project_file"))?;
    check_project(&p, "project")?;
    s.sealed(&p)?;
    let section = a["section"].as_str().unwrap_or("method");
    let count = |k: &str| p[k].as_array().map_or(0, Vec::len);
    let mut v = json!({"name":p["name"], "run_count":count("runs"), "trail_entries":count("trail")});
    if section == "method" {
        if !a["start"].is_null() || !a["most"].is_null() { return Err("start and most go with section runs or trail".into()) }
        v["method"] = p["method"].clone();
    } else {
        let first = a["start"].as_f64().unwrap_or(1.0) as usize;
        let most = a["most"].as_f64().unwrap_or(20.0) as usize;
        if first > count(section).max(1) { return Err(format!("{section} holds {} entries. Start at 1", count(section))) }
        let rows: Vec<Value> = p[section].as_array().into_iter().flatten().skip(first - 1).take(most).map(|r| {
            if section == "trail" { return r.clone() }
            Value::Object(r.as_object().into_iter().flatten().filter(|(k, _)| !matches!(k.as_str(), "data" | "also" | "vendor" | "kept" | "demo" | "data_from")).map(|(k, v)| (k.clone(), v.clone())).collect())
        }).collect();
        v["start"] = json!(first);
        if first + rows.len() <= count(section) { v["next"] = json!(first + rows.len()) }
        v[section] = json!(rows);
    }
    Ok(v)
}

/// A text argument. The schema has made sure that it is one.
pub fn word<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or_default()
}

/// Fields that go with every tool for a whole sequence, and further ones.
fn with(own: Value, more: &[Value]) -> Value {
    let mut all = json!({ "project_file": project_file(), "project": same_project(), "folder": text("Where file names in project start"), "allow_outside": allow_outside() });
    for part in std::iter::once(&own).chain(more) {
        for (k, v) in part.as_object().into_iter().flatten() {
            all[k] = v.clone();
        }
    }
    all
}
fn detail(run: bool) -> Value {
    let words: &[&str] = if run { &["summary", "run", "full"] } else { &["summary", "full"] };
    json!({ "detail": one_of(words, if run { "summary (default), run for everything about one run, or full, which needs save_as" } else { "summary (default) or full, which needs save_as" }), "save_as": to_file("ending in .json, for detail full") })
}
fn with_detail(mut own: Value, run: bool) -> Value {
    for (k, v) in detail(run).as_object().into_iter().flatten() {
        own[k] = v.clone();
    }
    own
}

fn measuring() -> Value {
    json!({
        "file": file(), "signal": signal(), "time_unit": time_unit(), "injection": injection(), "from": number("Leave out peaks before this time, such as the solvent front"), "to": number("Leave out peaks after this time"),
        "width": above_zero("Width at half height of the narrowest peak, in minutes. Best left out"), "widening": { "type": "number", "minimum": 0, "exclusiveMaximum": 1, "description": "How much wider peaks get per minute. Best left out" },
        "min_height": { "type": "number", "minimum": 0, "description": "Smallest height to keep" }, "slope": above_zero("Slope that starts a peak, per minute. Best left out"),
        "overlap": one_of(&["auto", "drop", "fit"], "Merged peaks. auto (default) fits curves where a cut would misplace area, drop always cuts at the valley, fit always fits"),
        "dips": yes("Count what goes below the baseline as peaks"),
    })
}
fn compare_takes() -> Value {
    let mut p = measuring();
    p.as_object_mut().map(|o| o.remove("signal"));
    p
}
fn find_peaks_takes() -> Value {
    let mut p = with_detail(measuring(), false);
    p["void"] = json!({ "type": "number", "minimum": 0, "description": "Void time, for retention factors" });
    p["edits"] = json!({ "type": "array", "maxItems": 200, "items": { "type": "object" }, "description": "Hand edits, in order, each like edit in try_changes. The answer says what each one did" });
    p
}
fn look_takes() -> Value {
    with(json!({
        "file": file(), "signal": signal(), "time_unit": time_unit(), "injection": injection(), "run": run(), "compound": text("Zoom to this compound"), "peak": { "type": "integer", "minimum": 1, "description": "Zoom to this peak, counted from 1" },
        "from": number("Start, in minutes"), "to": number("End, in minutes"), "changes": same_changes(), "panels": one_of(&["both", "full", "baseline"], "Default both"),
        "width": { "type": "integer", "minimum": 400, "maximum": 2000, "description": "Default 1200" }, "height": { "type": "integer", "minimum": 300, "maximum": 2000, "description": "Default 640" },
        "save_as": to_file("ending in .svg or .png, to keep the picture"),
    }), &[])
}

/// The sequence a call is about, wherever it comes from, and where its file names start.
/// `changes` in the call are not made here.
pub fn sequence_of(s: &mut Session, a: &Value) -> Result<(Value, PathBuf), String> {
    let given: Vec<&str> = ["project_file", "project", "file"].into_iter().filter(|k| !a[*k].is_null()).collect();
    match given[..] {
        ["project_file"] => {
            let file = word(a, "project_file");
            let (p, home) = (s.project(file)?, Path::new(file).parent().unwrap_or(Path::new(".")).to_path_buf());
            fence(s, &p, &home, a)?;
            Ok((p, home))
        }
        ["project"] => {
            let mut p = a["project"].clone();
            if p["runs"].is_null() {
                let folder = a["folder"].as_str().ok_or("project needs \"runs\", or folder to take every run in it")?;
                folder::as_runs(s, &mut p, folder)?;
            }
            Ok((p, PathBuf::from(a["folder"].as_str().unwrap_or("."))))
        }
        ["file"] => {
            let mut r = json!({ "file": a["file"] });
            for k in ["signal", "time_unit", "injection"] {
                if !a[k].is_null() { r[k] = a[k].clone() }
            }
            Ok((json!({ "method": {}, "runs": [r] }), PathBuf::from(".")))
        }
        // A folder by itself: every run in it, and no compounds yet.
        [] if a["folder"].is_string() => {
            let mut p = json!({});
            folder::as_runs(s, &mut p, word(a, "folder"))?;
            Ok((p, PathBuf::from(word(a, "folder"))))
        }
        [] => Err("give project_file or project, or a folder with runs".into()),
        _ => Err(format!("give only one of {}", given.join(" and "))),
    }
}

/// The one rule for files. A path in a call is the caller's own word, and is followed wherever it
/// leads. A name inside a project file is nobody's word: it is opened only in the folder of that
/// file, with every link followed, unless the call itself says allow_outside.
fn fence(s: &mut Session, p: &Value, home: &Path, a: &Value) -> Result<(), String> {
    if a["allow_outside"] == true { return Ok(()) }
    stays_inside(p, home)?;
    let home = if home.as_os_str().is_empty() { Path::new(".") } else { home };
    s.fence = Some(std::fs::canonicalize(home).map_err(|e| format!("{}: {}", home.display(), crate::session::trouble(&e)))?);
    Ok(())
}

fn verify_project(s: &mut Session, a: &Value) -> Result<Value, String> {
    let file = word(a, "project_file");
    let p = s.project(file)?;
    fence(s, &p, Path::new(file).parent().unwrap_or(Path::new(".")), a)?;
    s.verify(&p, file)
}

/// A project from a stranger could name any file on this computer, and saving would pack it up.
fn stays_inside(p: &Value, home: &Path) -> Result<(), String> {
    let root = |p: &Path| std::fs::canonicalize(if p.as_os_str().is_empty() { Path::new(".") } else { p });
    for r in p["runs"].as_array().into_iter().flatten().filter(|r| r["data"].is_null() && r["demo"].is_null()) {
        let name = r["path"].as_str().or(r["file"].as_str()).unwrap_or_default();
        // Looked at as text first, since only asking about a network path can already reach out.
        let plain = Path::new(name).components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir)) && !name.contains("\\\\");
        let inside = plain && match (root(home), root(&home.join(name))) { (Ok(h), Ok(f)) => f.starts_with(h), _ => true };
        if !inside {
            return Err(crate::session::leads_out(name));
        }
    }
    Ok(())
}

/// The Compare and Together pages keep the detector, names and hand edits.
/// Only those settings and the integration method belong in a comparison.
pub fn comparison(s: &mut Session, a: &Value) -> Result<Value, String> {
    if let Some(key) = ["signal", "time_unit", "from", "to", "injections"].into_iter().find(|k| !a[*k].is_null()) {
        return Err(format!("the project supplies its own settings. Omit {key} or compare raw files"));
    }
    let (p, home) = sequence_of(s, a)?;
    let mut batch = s.ready(&p, &home)?;
    for run in batch["runs"].as_array_mut().into_iter().flatten() {
        if let Some(o) = run.as_object_mut() {
            o.retain(|k, _| matches!(k.as_str(), "id" | "signal" | "role" | "sample" | "edits" | "file" | "reference"));
        }
    }
    Ok(batch)
}

/// The longest answer to give in full. Programs that run agents hide longer ones.
pub const LONG: usize = 40_000;

/// Gives a result as short or as long as asked for.
fn answer(v: &Value, a: &Value, unit: &str) -> Result<Value, String> {
    if a["detail"] != "run" && !a["run"].is_null() {
        return Err("run goes with detail run".into());
    }
    match word(a, "detail") {
        "run" => no_place(a).and_then(|_| Ok(a["run"].as_f64().ok_or("detail run needs \"run\"")? as usize)).and_then(|n: usize| brief::run(v, n)),
        "full" => full(v, a),
        _ => no_place(a).map(|_| brief::sequence(v, unit)),
    }
}
fn no_place(a: &Value) -> Result<(), String> {
    if a["save_as"].is_null() { Ok(()) } else { Err("save_as goes with detail full. To keep a project use save_project, for a table export_table".into()) }
}
fn full(v: &Value, a: &Value) -> Result<Value, String> {
    let mut spoken = v.clone();
    outward(&mut spoken);
    let text = spoken.to_string();
    match a["save_as"].as_str() {
        Some(to) => {
            write_new(to, &["json"], text.as_bytes())?;
            Ok(json!({ "saved": to, "characters": text.len(), "verdict": brief::verdict(v), "failed_checks": v["failed_checks"] }))
        }
        None if text.len() > LONG => Err(format!("in full this is {} characters, which is more than most agents are shown. Pass save_as to write it to a new .json file, or use detail summary", text.len())),
        None => Ok(spoken),
    }
}

fn unit_of(p: &Value) -> &str {
    p["method"]["calibration"]["unit"].as_str().unwrap_or("")
}

fn find_peaks(s: &mut Session, a: &Value) -> Result<Value, String> {
    a["edits"].as_array().into_iter().flatten().enumerate().try_for_each(|(i, e)| check(e, &edit(), &format!("edits[{i}]")))?;
    let v = s.peaks(word(a, "file"), a)?;
    if a["detail"] == "full" { full(&v, a) } else { no_place(a).map(|_| brief::one_file(&v)) }
}

fn process_sequence(s: &mut Session, a: &Value) -> Result<Value, String> {
    let (p, home) = sequence_of(s, a)?;
    let v = s.process(&p, &home)?;
    answer(&v, a, unit_of(&p))
}

pub fn try_changes(s: &mut Session, a: &Value) -> Result<Value, String> {
    let (mut p, home) = sequence_of(s, a)?;
    let before = s.process(&p, &home)?;
    let made = changes::apply(&mut p, &a["changes"])?;
    p.as_object_mut().map(|o| o.remove("trail"));
    let after = s.process(&p, &home)?;
    Ok(changes::compare(&before, &after, &changes::in_words(made, &after)))
}

fn save_project(s: &mut Session, a: &Value) -> Result<Value, String> {
    if !a["file"].is_null() {
        return Err("save_project takes a project or project_file".into());
    }
    let (p, home) = sequence_of(s, a)?;
    s.save(&p, &home, word(a, "save_as"), a["for_person"].as_str(), &a["changes"])
}

fn export_table(s: &mut Session, a: &Value) -> Result<Value, String> {
    let what = word(a, "what");
    if let Some(to) = a["save_as"].as_str() {
        if !a["start"].is_null() || !a["most"].is_null() { return Err("save_as writes all rows. Omit start and most".into()) }
        may_write(to, &table::ENDINGS)?;
        let (p, v) = changed(s, a)?.0;
        return table::write(&p, &v, what, to);
    }
    let (p, v) = changed(s, a)?.0;
    let rows = table::rows(&p, &v, what);
    let start = a["start"].as_f64().unwrap_or(1.0) as usize;
    let most = a["most"].as_f64().unwrap_or(20.0) as usize;
    if start > (rows.len() - 1).max(1) { return Err(format!("{} rows. Start at 1", rows.len() - 1)) }
    let end = (start + most).min(rows.len());
    Ok(json!({"columns":rows[0],"rows":rows[start..end],"start":start,"total":rows.len()-1,
        "next":(end < rows.len()).then_some(end),"verdict":brief::verdict(&v),"amount_unit":v["amount_unit"],
        "response":(what == "calibration").then(|| table::response(&p, &v))}))
}

fn export_file(s: &mut Session, a: &Value) -> Result<Value, String> {
    may_write(word(a, "save_as"), &["xlsx", "csv", "cdf"])?;
    let (p, home) = sequence_of(s, a)?;
    export::project(s, &p, &home, word(a, "save_as"))
}

/// A sequence with the changes of a call made, worked through: the project, its result, and the
/// engine's number for every run.
#[allow(clippy::type_complexity)]
pub fn changed(s: &mut Session, a: &Value) -> Result<((Value, Value), Vec<u32>), String> {
    let (mut p, home) = sequence_of(s, a)?;
    if a["changes"].is_array() {
        s.sealed(&p)?;
        changes::apply(&mut p, &a["changes"])?;
        p.as_object_mut().map(|o| o.remove("trail"));
    }
    let (v, ids) = s.sequence(&p, &home)?;
    Ok(((p, v), ids))
}

/// The list as an agent gets it, always in the same order.
pub fn listed() -> Vec<Value> {
    TOOLS.iter().map(|t| json!({ "name": t.name, "description": t.about, "inputSchema": object((t.takes)(), t.needs), "annotations": { "readOnlyHint": !t.acts, "openWorldHint": false } })).map(|mut t| {
        // Only for a tool that writes does it mean anything whether it destroys.
        if t["annotations"]["readOnlyHint"] == false { t["annotations"]["destructiveHint"] = json!(false) }
        t
    }).collect()
}
