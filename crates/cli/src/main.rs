mod brief;
mod changes;
mod cli;
mod folder;
mod live;
mod look;
mod many;
mod export;
mod explain;
mod mcp;
mod names;
mod plan;
mod report;
mod schema;
mod session;
mod spectra;
mod table;
mod tools;
mod together;
mod two;
mod words;

use cli::{command, Command, Takes, COMMANDS};
use many::Form;
use serde_json::{json, Value};
use session::{tidy, Session};
use std::{path::Path, process::exit};

const EXAMPLE: &str = r#"{
  "method": {
    "compounds": [
      { "name": "Caffeine", "retention_min": 8.47, "window_min": 0.15 }
    ],
    "calibration": { "curve": "linear", "weight": "1/x", "unit": "mg/L" }
  },
  "runs": [
    { "file": "blank.cdf", "role": "blank" },
    { "file": "standard-1.cdf", "role": "standard", "amount": 1 },
    { "file": "standard-10.cdf", "role": "standard", "amount": 10 },
    { "file": "standard-50.cdf", "role": "standard", "amount": 50 },
    { "file": "coffee.cdf", "sample": "Filter coffee", "dilution": 10 }
  ]
}
"#;

const ABOUT_PROJECT: &str = "
File names start from the folder this file is in. A run without a role is a sample.

Also possible, all optional:
  method.calibration   curve: linear, linear_zero, quadratic or one_point (a single standard, for
                       samples from 80 to 120% of it). weight: none, 1/x or 1/x2.
                       height: true for heights in place of areas. internal: the name of the
                       compound that serves as internal standard. Give what was added as an
                       amount of it in every run, or in none when it is always the same.
                       bracketing: each uses the standards before and after a sample, which takes
                       out drift. overall wants standards on both sides and pools them all
  method.integration   peak_width_min, widening, slope, min_height, from_min, to_min,
                       overlap: auto, drop or fit. dips: true counts what goes below the
                       baseline as peaks. Measured from the standards when left out
  method.fixed_windows true keeps the time windows in place in a run that came early or late
  method.void_min      Void time, for retention factors
  method.limits        min_resolution, min_tailing, max_tailing, min_plates,
                       min_signal_to_noise, min_r2, max_error_percent (standards and checks, 15
                       unless you say so), max_rsd_percent, max_drift_percent,
                       internal_range_percent: [50, 150], max_blank_percent
  method.related       Impurities as percentages. main: the compound to compare with. against:
                       total, main or reference. reference: { sample, percent } for a diluted
                       solution. threshold_percent, limit_percent, limit_total_percent,
                       ignore_before_min, round_first. A compound may have relative_response and
                       limit_percent of its own
  method.uniformity    { compound }: content uniformity over 10 or 30 runs, each with a prep that
                       has a label_claim and no weight
  a run                amounts: { compound: amount } where a standard holds different amounts
                       signal: number or name of the detector signal
                       time_unit: minutes or seconds, for text that does not say
                       dilution: times a sample was diluted. Taken from the file when it says so
                       prep: how the solution was made. weight, purity_percent, volumes: [50, [5,
                       50]] for 50 mL and then 5 to 50, unit_weight, label_claim, recovery_percent.
                       In a standard it gives the amount, in a sample the content
                       injection: number or name of the run in a file that holds several
                       skip: compounds to leave out of the curve
                       bands: [{ nm: 280, width: 4 }] adds traces out of its spectra, as signals
                       named 280 nm, 4 nm wide
                       edits: { kind: set, start_min, end_min }, { kind: split, at_min }
                       or { kind: remove, start_min, end_min }

For runs measured in millilitres, such as those from UNICORN, every value that ends in _min is in ml.
";

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.into_string().unwrap_or_else(|a| usage(&format!("{} holds characters that are not text. Rename the file", a.to_string_lossy())))).collect();
    let json = args.iter().take_while(|a| *a != "--").any(|a| a == "--json");
    let asks = |list: &[&str]| args.iter().take_while(|a| *a != "--").any(|a| list.contains(&a.as_str()));
    // Options may stand in front of the command.
    let at = first_word(&args);
    let word = at.map(|i| args[i].as_str()).unwrap_or("");
    let rest: Vec<String> = args.iter().enumerate().filter(|(i, _)| Some(*i) != at).map(|(_, a)| a.clone()).collect();
    if asks(&["--help", "-h", "-?", "/?"]) || word == "help" {
        let topic = if word == "help" { rest.iter().find(|a| !a.starts_with('-')).map_or("", String::as_str) } else { command(word).map_or("", |c| c.name) };
        let (text, beside) = if topic.is_empty() && !json { (cli::short(), String::new()) } else { cli::help(topic, json).unwrap_or_else(|e| usage(&e)) };
        say(&text);
        eprint!("{beside}");
        return;
    }
    if word == "version" || word.is_empty() && asks(&["--version", "-V", "-v"]) {
        say(&if json { format!("{}\n", json!({ "name": "isocratic", "version": isocratic_core::VERSION })) } else { format!("isocratic {}\n", isocratic_core::VERSION) });
        return;
    }
    if let Some(c) = command(word) { return start(c, &rest) }
    if word.is_empty() {
        match args.iter().find(|a| !["--json", "--"].contains(&a.as_str())) {
            Some(a) => usage(&format!("there is no option {a} without a command")),
            None => { say(&if json { cli::help("", true).map_or_else(|e| usage(&e), |h| h.0) } else { cli::short() }); return }
        }
    }
    // No command, but a file or a folder: what most people want to see of it.
    let path = Path::new(word);
    let several = args.iter().filter(|a| Path::new(a).exists()).count() > 1;
    let looks_like_a_file = word == "-" || word.contains(['.', '/', '\\', '*', '?']);
    if !path.exists() && !looks_like_a_file {
        let whole = args.iter().filter(|a| !a.starts_with("--")).cloned().collect::<Vec<_>>().join(" ");
        usage(&if Path::new(&whole).exists() { cli::in_quotes(&whole) } else { cli::unknown(word) })
    }
    let run = path.extension().is_some_and(|x| session::RUN_FOLDERS.iter().any(|e| x.eq_ignore_ascii_case(e)));
    let name = if export::is_project(word) { "process" } else if path.is_dir() && !run && !several && rest.iter().all(|a| a == "--json") { "folder" } else { "peaks" };
    command(name).into_iter().for_each(|c| start(c, &args))
}

/// Where the first word is that is neither an option nor the value of one.
fn first_word(args: &[String]) -> Option<usize> {
    let mut i = 0;
    while let Some(a) = args.get(i) {
        if a == "-" || !a.starts_with('-') { return Some(i) }
        let value = ["-o","--out","--output"].contains(&a.as_str()) || COMMANDS.iter().flat_map(|c| c.options).any(|o| a.strip_prefix("--") == Some(o.name) && o.takes != Takes::Nothing);
        i += if value { 2 } else { 1 };
    }
    None
}

fn start(c: &'static Command, args: &[String]) {
    let mut a = cli::parse(c, args).unwrap_or_else(|e| usage(&format!("{e}. isocratic help {} says more", c.name)));
    if c.words.1 > 3 { a.words = wild(&a.words).unwrap_or_else(|e| fail(&e, a.json)) }
    // A fault here is ours, and must not look like one of the data.
    std::panic::set_hook(Box::new(|_| {}));
    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(c.name, &a.words, a.flags, a.json))).unwrap_or_else(|_| Err("this went wrong inside Isocratic. That is a mistake in Isocratic, not in your data".into()));
    match done {
        Ok((text, code)) => { say(&text); exit(code) }
        Err(e) => {
            // A name with spaces falls apart unless it is quoted.
            let whole = a.words.join(" ");
            fail(&if a.words.len() > 1 && Path::new(&whole).exists() { cli::in_quotes(&whole) } else { e }, a.json)
        }
    }
}

/// Windows hands *.cdf on as it stands. Every other system has looked the names up already.
fn wild(words: &[String]) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for w in words {
        let path = Path::new(w);
        let pattern = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !pattern.contains(['*', '?']) || path.exists() { out.push(w.clone()); continue }
        let folder = path.parent().unwrap_or(Path::new(""));
        let mut hits: Vec<String> = std::fs::read_dir(if folder.as_os_str().is_empty() { Path::new(".") } else { folder }).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| !n.starts_with('.') && fits(&pattern, &n.to_lowercase())).collect();
        if hits.is_empty() { return Err(format!("{w}: nothing here has a name like that")) }
        hits.sort_by_cached_key(|n| (folder::counted(n), n.clone()));
        out.extend(hits.into_iter().map(|n| folder.join(n).to_string_lossy().into_owned()));
    }
    Ok(out)
}

/// Whether a name fits a pattern with * for anything and ? for one letter.
fn fits(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    // Where the last star stood, and how much of the name it has taken so far.
    let (mut i, mut k, mut star) = (0, 0, None);
    while k < n.len() {
        if i < p.len() && p[i] == '*' { star = Some((i, k)); i += 1 }
        else if i < p.len() && (p[i] == '?' || p[i] == n[k]) { i += 1; k += 1 }
        else if let Some((s, from)) = star { star = Some((s, from + 1)); i = s + 1; k = from + 1 }
        else { return false }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// Runs one command. Gives what to print and the exit code.
fn work(name: &str, words: &[String], mut o: Value, json: bool) -> Result<(String, i32), String> {
    let mut s = Session { time_unit: o["time_unit"].clone(), injection: o["injection"].clone(), ..Session::default() };
    let form = if o["summary"] == true { Form::Summary } else if json { Form::Json } else if o["csv"] == true { Form::Csv } else { Form::Words };
    let word = |i: usize| words.get(i).map_or("", String::as_str);
    let f = word(0);
    if let Some(changes) = o["changes"].as_str() {
        if changes == "-" && f == "-" { usage("only one input can come from stdin. Give one file by name") }
        let changes = s.json(changes, "changes")?;
        schema::check(&changes, &schema::changes(), "changes")?;
        o["changes"] = changes;
    }
    // What a command found, for programs or for people.
    let shown = |v: Value, people: &dyn Fn(&Value) -> String| (if json { let mut v = v; session::outward(&mut v); format!("{}\n", quiet(&v.to_string())) } else { words::safe(&people(&v)) }, 0);
    let plainly = |v: &Value| { let mut v = v.clone(); session::in_its_unit(&mut v); session::tidy_all(&mut v); session::plain(&v) };
    Ok(match name {
        "schema" => shown(cli::catalog(f).unwrap_or_else(|e| usage(&e)), &plainly),
        "call" => {
            let Some(tool) = tools::TOOLS.iter().find(|t| t.name == f) else {
                usage(&format!("no tool named {}. Run isocratic schema for the list", tidy(f)));
            };
            let args = if words.len() == 1 { json!({}) } else { s.json(word(1), "tool arguments")? };
            let who = session::Agent { name: "isocratic call".into(), version: isocratic_core::VERSION.into() };
            // A slip in the arguments is answered with the place to look them up.
            schema::check_call(&args, &schema::object((tool.takes)(), tool.needs), tool.name).map_err(|e| format!("{e}. isocratic schema tool:{} shows what it takes", tool.name))?;
            let mut v = tools::invoke(tool, &args, who, None)?;
            // A picture is a file here. As base64 it would fill the screen of whoever reads this.
            if v.as_object_mut().and_then(|o| o.remove("picture")).is_some() && !v["saved"].is_string() {
                v["picture"] = json!("left out. Pass save_as, ending in .png or .svg, to keep it");
            }
            // Full tool results have already numbered peaks on the way out.
            session::in_its_unit(&mut v);
            (format!("{}\n", quiet(&v.to_string())), 0)
        }
        "try" => {
            if f == "-" { usage("give the run or project by name. Use - for the changes") }
            o[if export::is_project(f) { "project_file" } else { "file" }] = json!(f);
            o["allow_outside"] = json!(true);
            o["changes"] = s.json(word(1), "changes")?;
            shown(tools::try_changes(&mut s, &o)?, &plainly)
        }
        "peaks" => (String::new(), many::peaks(words, &o, form)?),
        "watch" => (String::new(), many::watch(f, &o, form)?),
        "read" => shown(s.open(f)?, &words::read),
        "trace" | "spectra" => {
            let file = if export::is_project(f) {
                o["project_file"] = json!(f);
                o["allow_outside"] = json!(true);
                ""
            } else { f };
            if name == "spectra" { shown(spectra::read(&mut s, file, &o)?, &|v| words::folded(&spectra::words(v))) }
            else if json { shown(s.sketch(file, &o)?, &plainly) }
            else { (s.trace(file, &o)?, 0) }
        }
        "compare" if o["summary"] == true => shown(brief::instrument(&s.compare(f, &o)?), &plainly),
        "compare" => shown(s.compare(f, &o)?, &words::instrument),
        "folder" => shown(folder::read(&mut s, &json!({ "folder": f, "most": 5000 }))?, &words::folder),
        "together" if words.is_empty() && o["demo"] != true => usage("together needs files or a folder: isocratic together data/"),
        "together" => { let t = together::command(words, &o, json)?; (if json { quiet(t.trim_end()) + "\n" } else if o["table"] == true { words::safe(&t) } else { words::folded(&words::safe(&t)) }, 0) }
        "diff" if words.len() == 1 && o["injections"].is_null() && o["runs"].is_null() => usage("diff takes two runs, the reference first: isocratic diff before.cdf after.cdf"),
        "diff" => { let t = two::command(words, &o, json)?; (if json { quiet(t.trim_end()) + "\n" } else { words::safe(&t) }, 0) }
        "explain" => { let t = explain::command(f, &o, json)?; (if json { quiet(t.trim_end()) + "\n" } else { words::folded(&words::safe(&t)) }, 0) }
        "process" | "demo" => {
            let f = if name == "demo" { "demo" } else { f };
            let p = s.project(f)?;
            let mut v = s.process(&p, folder_of(f))?;
            let failed = name == "process" && v["failed_checks"].as_array().is_some_and(|f| !f.is_empty());
            let unit = p["method"]["calibration"]["unit"].as_str().unwrap_or("");
            let text = match o["run"].as_u64() {
                Some(n) if o["summary"] == true => shown(brief::run(&v, n as usize)?, &plainly).0,
                None if o["summary"] == true => shown(brief::sequence(&v, unit), &plainly).0,
                Some(n) => {
                    let one = words::one_run(&v, unit, n as usize)?;
                    if json { let run = v["runs"][n as usize - 1].take(); v["runs"] = json!([run]); shown(v, &plainly).0 } else { words::safe(&one) }
                }
                None => shown(v, &|v| words::sequence(v, unit, &quoted(f))).0,
            };
            (text, if failed { 3 } else { 0 })
        }
        "report" => {
            o["project_file"] = json!(f);
            o["allow_outside"] = json!(true);
            o["charts"] = json!(o["no_charts"] != true);
            if words.len() == 1 || word(1) == "-" {
                if json { usage("give a new .html file with --json, or omit --json to print the report") }
                (report::html(&mut s, &o)?.0, 0)
            } else {
                o["save_as"] = json!(word(1));
                shown(report::save(&mut s, &o)?, &|v| format!("Saved {}. {}\n", word(1), tools::word(v, "verdict")))
            }
        }
        "table" => {
            let (what, to) = (word(1), word(2));
            if !table::KINDS.contains(&what) { usage(&format!("a table is {}, not \"{}\"", table::KINDS.join(", "), tidy(what))) }
            let to = if to == "-" { "" } else { to };
            if !to.is_empty() { session::may_write(to, &table::ENDINGS)? }
            o["project_file"] = json!(f);
            o["allow_outside"] = json!(true);
            let (p, v) = tools::changed(&mut s, &o)?.0;
            if to.is_empty() && !json { return Ok((table::text(&p, &v, what), 0)) }
            if to.is_empty() {
                let mut rows = table::rows(&p, &v, what);
                return Ok(shown(json!({ "columns": rows.remove(0), "rows": rows, "amount_unit":v["amount_unit"], "response":(what == "calibration").then(|| table::response(&p, &v)), "verdict":brief::verdict(&v) }), &plainly))
            }
            shown(table::write(&p, &v, what, to)?, &|v| format!("Saved {} with {} rows\n", to, v["rows"]))
        }
        "export" => shown(export::file(&mut s, f, word(1), &o)?, &|v| v["saved"].as_array().into_iter().flatten().chain(v["notes"].as_array().into_iter().flatten()).enumerate().map(|(i, t)| format!("{}{}\n", if i < v["saved"].as_array().map_or(0, Vec::len) { "Saved " } else { "" }, t.as_str().unwrap_or(""))).collect()),
        "save" => { let p = s.project(f)?; shown(s.save(&p, folder_of(f), word(1), None, &o["changes"])?, &|v| format!("Saved {} with {} inside. It opens in the app\nChecks passed: {}, failed: {}\n", word(1), if v["runs"] == 1 { "1 run".into() } else { format!("{} runs", v["runs"]) }, v["passed"], v["failed"])) }
        "look" => {
            let to = if words.len() > 1 { word(1).to_string() } else { format!("{}.png", Path::new(f).file_stem().map_or("run".into(), |n| n.to_string_lossy().into_owned())) };
            (o[if export::is_project(f) { "project_file" } else { "file" }], o["save_as"], o["allow_outside"]) = (json!(f), json!(to), json!(true));
            let mut v = look::tool(&mut s, &o).map_err(|e| if words.len() < 2 && e.contains("already exists") { format!("{to} already exists. Name another: isocratic look {} new.png", quoted(f)) } else { e })?;
            v.as_object_mut().map(|o| o.remove("picture"));
            shown(v, &words::picture)
        }
        "plan" => shown(plan::file(&mut s, f, json && o["summary"] != true)?, &|v| words::folded(&plainly(v))),
        "verify" => shown(s.verify_file(f)?, &plainly),
        "completions" => (cli::completions(f).unwrap_or_else(|e| usage(&e)), 0),
        "mcp" => { mcp::serve(); (String::new(), 0) }
        _ => unreachable!("command without a handler"),
    })
}

/// JSON in which no character can steer a terminal. They are written as codes, so nothing is lost.
pub fn quiet(text: &str) -> String {
    text.chars().map(|c| if session::steers(c) { format!("\\u{:04x}", c as u32) } else { c.into() }).collect()
}

/// A name as it has to be typed.
pub fn quoted(name: &str) -> String {
    if name.chars().all(|c| c.is_alphanumeric() || "._-/\\:".contains(c)) { name.into() } else { format!("\"{name}\"") }
}

/// Prints, and stops without fuss when whatever reads the output has seen enough.
pub fn say(text: &str) -> bool {
    let mut out = std::io::stdout().lock();
    std::io::Write::write_all(&mut out, text.as_bytes()).and_then(|_| std::io::Write::flush(&mut out)).is_ok()
}

/// Where a project's file names start from.
fn folder_of(file: &str) -> &Path {
    Path::new(file).parent().unwrap_or(Path::new("."))
}

fn fail(e: &str, json: bool) -> ! {
    if json { say(&format!("{}\n", quiet(&json!({ "error": e }).to_string()))); }
    eprintln!("isocratic: {}", tidy(e));
    exit(1)
}

fn usage(why: &str) -> ! {
    let args = std::env::args_os().skip(1).take_while(|a| a != "--").collect::<Vec<_>>();
    if args.iter().any(|a| a == "--json" || a == "--summary") || matches!(args.first().and_then(|a| a.to_str()), Some("schema" | "call" | "try")) {
        say(&format!("{}\n", quiet(&json!({ "error": why }).to_string())));
    }
    eprintln!("isocratic: {}", tidy(why));
    exit(2)
}

#[cfg(test)]
mod tests {
    #[test]
    fn patterns_fit_as_in_a_shell() {
        for (p, n, yes) in [("*.cdf", "a.cdf", true), ("*.cdf", "a.cdf.txt", false), ("run?.csv", "run1.csv", true), ("run?.csv", "run10.csv", false), ("*a*b*", "xxaxxbxx", true), ("*a*b", "ab", true), ("*", "", true), ("a*", "b", false)] {
            assert_eq!(super::fits(p, n), yes, "{p} {n}");
        }
        // Many stars and no hit must not take for ever.
        assert!(!super::fits(&"*a".repeat(40), &"a".repeat(39)));
    }
}
