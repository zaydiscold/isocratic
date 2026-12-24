mod brief;
mod changes;
mod folder;
mod live;
mod look;
mod export;
mod explain;
mod mcp;
mod plan;
mod schema;
mod session;
mod spectra;
mod table;
mod tools;
mod together;

use serde_json::{json, Value};
use session::Session;
use std::process::exit;

const HELP: &str = "isocratic: review and process chromatography data

  isocratic folder <folder>         The runs in a folder, and what each one probably is
  isocratic read <file>             What a file holds
  isocratic peaks <file> [options]  Find and measure peaks
  isocratic trace <file>            The trace as CSV
  isocratic spectra <file>          Whether each peak keeps one spectrum across its width
        [--at min] [--nm nm] [--width nm] [--blank file]
                                    The spectrum at a time, the peaks at a wavelength
  isocratic compare <file>          Our peaks beside the instrument software's, for every signal
                                    that came with a peak table (.D folder, .cdf, LabSolutions text)
  isocratic together <files or folder>
                                    Many runs side by side: which differ from the rest, and where
  isocratic plan <plan.json>        When everything would leave under another gradient, from two or
                                    more runs with different ones. isocratic help plan shows one
  isocratic process <project.json>  Run a whole sequence: peaks, calibration, amounts, checks
  isocratic explain <project> --run <name> --compound <name>
                                    One result: how it came about, how steady it is, what would
                                    move it. Without --run and --compound, a word for every result
  isocratic save <project.json> <new.isocratic>
                                    The same, kept as one sealed file that opens in the app
  isocratic export <file or project> <new file>
                                    For other programs. The ending says what it becomes: .xlsx with
                                    live formulas, .csv with one row per run and compound, or .cdf
                                    for chromatography software, one file per run
  isocratic table <project> <what> <new.csv>
                                    Results as a table: amounts, peaks, checks or calibration
  isocratic look <file or project> <new.png or .svg>
                                    A picture of a run or a peak with its baselines
  isocratic verify <project>        Check the audit trail and the file fingerprints
  isocratic demo                    Process the built-in demo sequence
  isocratic mcp                     Serve these tools to an agent over stdin and stdout
  isocratic help project            A project.json to start from

A file is AIA/ANDI .cdf, Agilent .ch, .uv, .dx, a .D folder or an OpenLab .sirslt or .rslt folder,
Shimadzu .lcd or .gcd, a Waters MassLynx .raw folder, Chromeleon .cmbx, a UNICORN result .zip, or
text from LabSolutions, Chromeleon, Empower, UNICORN, EZChrom or a spreadsheet.

A run from UNICORN is measured in millilitres. Everything about it is then in ml, options too, and
its areas are signal times ml.

Options for peaks, compare and the export of a single run. Whatever you leave out is measured from the run itself:
  --signal <n or name>   Which detector signal, from 0
  --injection <n or name>  Which run in a file or folder that holds several, from 1.
                         Also works for read and trace. read without it lists them
  --from <min>  --to <min>          Ignore peaks outside this time
  --width <min>          Width at half height of the narrowest peak
  --widening <v>         How much wider peaks get with every minute. 0 for a gradient
  --slope <v>            Slope that starts a peak, per minute
  --min-height <v>       Smallest height to keep
  --overlap <word>       Merged peaks: auto fits curves where a cut misplaces area,
                         drop always cuts at the valley, fit always fits
  --dips                 Count what goes below the baseline as peaks too, as with
                         refractive index or indirect UV
  --void <min>           Void time, for retention factors

Options for look: --signal, --from and --to as above, and
  --run <n>              Which run of the project, from 1
  --compound <name>  --peak <n>     Zoom to one peak
  --panels <word>        both, full (the whole height) or baseline (only the bottom)

A text file that does not say whether its times are minutes or seconds is noted as such. Settle it
with --time-unit seconds, which also works for read, trace, look and export.

Add --json for machine-readable output. Exit codes: 0 fine, 1 could not be done,
2 wrong usage, 3 process ran and some checks failed.";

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
                       overlap: auto, drop or fit. Measured from the standards when left out.
                       dips: true counts what goes below the baseline as peaks too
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
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "together") && !args.iter().any(|a| a == "--help" || a == "-h") {
        return together::run(&args[1..]);
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return say(&format!("{HELP}\n"));
    }
    if args.first().is_some_and(|a| a == "spectra") {
        return spectra::run(&args[1..]);
    }
    let json = args.iter().position(|a| a == "--json").map(|i| args.remove(i)).is_some();
    if args.first().is_some_and(|a| a == "explain") {
        return explain::run(&args[1..], json);
    }
    let mut flags = serde_json::Map::new();
    while let Some(i) = args.iter().position(|a| a.starts_with("--") && a != "--version") {
        let key = args.remove(i);
        if key == "--dips" {
            flags.insert("dips".into(), json!(true));
            continue;
        }
        let word = (i < args.len()).then(|| args.remove(i)).unwrap_or_default();
        let number = word.parse::<f64>().ok().filter(|v| v.is_finite());
        let value = match (key.as_str(), number) {
            ("--overlap", _) if ["auto", "drop", "fit"].contains(&word.as_str()) => json!(word),
            ("--signal" | "--injection", None) if !word.is_empty() => json!(word),
            ("--time-unit", _) if ["minutes", "seconds"].contains(&word.as_str()) => json!(word),
            ("--time-unit", _) => usage("--time-unit is minutes or seconds"),
            ("--panels", _) if ["both", "full", "baseline"].contains(&word.as_str()) => json!(word),
            ("--panels", _) => usage("--panels is both, full or baseline"),
            ("--compound", _) if !word.is_empty() => json!(word),
            ("--run" | "--peak", Some(v)) if v >= 1.0 && v.fract() == 0.0 => json!(v as u64),
            ("--run" | "--peak", _) => usage(&format!("{key} needs a whole number from 1")),
            ("--injection", Some(v)) if v >= 1.0 && v.fract() == 0.0 => json!(v as u64),
            ("--injection", _) => usage("--injection is a number from 1, or a name"),
            ("--signal" | "--width" | "--widening" | "--from" | "--to" | "--min-height" | "--slope" | "--void", Some(v)) => json!(v),
            ("--overlap", _) => usage("--overlap is auto, drop or fit"),
            ("--signal" | "--compound" | "--width" | "--widening" | "--from" | "--to" | "--min-height" | "--slope" | "--void", _) => usage(&format!("{key} needs a value")),
            _ => usage(&format!("there is no option {key}")),
        };
        flags.insert(key[2..].replace('-', "_"), value);
    }
    let mut s = Session::default();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if words.first().is_some_and(|w| ["read", "peaks", "trace", "compare", "export"].contains(w)) {
        s.time_unit = flags.remove("time_unit").unwrap_or(Value::Null);
        s.injection = flags.remove("injection").unwrap_or(Value::Null);
    }
    // An option that would do nothing is a slip, and says so.
    let takes: &[&str] = match words.first() {
        Some(&"peaks") => &["signal", "from", "to", "width", "widening", "slope", "min_height", "overlap", "dips", "void"],
        Some(&"compare") => &["from", "to", "width", "widening", "slope", "min_height", "overlap", "dips"],
        Some(&"trace") => &["signal"],
        Some(&"export") => &["signal", "from", "to", "width", "widening", "slope", "min_height", "overlap", "dips", "void"],
        Some(&"look") => &["signal", "from", "to", "run", "compound", "peak", "panels", "time_unit"],
        _ => &[],
    };
    if let Some(k) = flags.keys().find(|k| !takes.contains(&k.as_str())) {
        usage(&format!("--{} does nothing here", k.replace('_', "-")));
    }
    let flags = Value::Object(flags);
    let result = match words[..] {
        ["read", f] => s.open(f),
        ["peaks", f] => s.peaks(f, &flags),
        ["trace", f] => match s.trace(f, &flags["signal"]) {
            Ok(t) => return say(&t),
            Err(e) => Err(e),
        },
        ["process", f] => s.process_file(f),
        ["save", f, to] => Session::project(f).and_then(|p| s.save(&p, folder_of(f), to, None, &Value::Null)),
        ["export", f, to] => export::file(&mut s, f, to, &flags),
        ["compare", f] => s.compare(f, &flags),
        ["folder", f] => folder::read(&mut s, &json!({ "folder": f, "most": 500 })).map(|v| listing(v, json)),
        ["table", f, what, to] => {
            let tables = ["amounts", "peaks", "checks", "calibration"];
            if !tables.contains(&what) { usage(&format!("a table is {}", tables.join(", "))) }
            session::may_write(to, &table::ENDINGS).and_then(|_| Session::project(f)).and_then(|p| { let v = s.process(&p, folder_of(f))?; table::write(&p, &v, what, to) })
        }
        ["look", f, to] => {
            let mut a = flags.clone();
            let project = f == "demo" || [".json", ".isocratic"].iter().any(|e| f.to_lowercase().ends_with(e));
            (a[if project { "project_file" } else { "file" }], a["save_as"], a["allow_outside"]) = (json!(f), json!(to), json!(true));
            look::tool(&mut s, &a).map(|mut v| { v.as_object_mut().map(|o| o.remove("picture")); v })
        }
        ["plan", f] => plan::file(&mut s, f, json),
        ["verify", f] => s.verify_file(f),
        ["demo"] => s.demo(),
        ["mcp"] => return mcp::serve(),
        ["--version"] => return println!("isocratic {}", isocratic_core::VERSION),
        [] | ["help"] => return say(&format!("{HELP}\n")),
        ["help", "plan"] => return say(plan::EXAMPLE),
        ["help", "project"] if json => return say(EXAMPLE),
        ["help", "project"] => return say(&format!("{EXAMPLE}{ABOUT_PROJECT}")),
        _ => usage("unknown command"),
    };
    match result {
        Ok(mut v) => {
            session::in_its_unit(&mut v);
            if json {
                say(&format!("{}\n", quiet(&v.to_string())));
            } else {
                session::tidy_all(&mut v);
                say(&session::plain(&v));
            }
            if words[0] == "process" && v["failed_checks"].as_array().is_some_and(|f| !f.is_empty()) {
                exit(3)
            }
        }
        Err(e) => {
            if json { say(&format!("{}\n", quiet(&json!({ "error": e }).to_string()))) } else { eprintln!("isocratic: {}", session::tidy(&e)) }
            exit(1)
        }
    }
}

/// JSON in which no character can steer a terminal. They are written as codes, so nothing is lost.
fn quiet(text: &str) -> String {
    text.chars().map(|c| if session::steers(c) { format!("\\u{:04x}", c as u32) } else { c.into() }).collect()
}

/// The rows of a folder as things with names, which `plain` lays out as a table.
fn listing(mut v: Value, json: bool) -> Value {
    if !json {
        let rows: Vec<Value> = v["rows"].as_array().into_iter().flatten().map(|r| json!({ "file": r[0], "sample": r[1], "role": r[2], "amount": r[3], "unit": r[4], "why": r[5], "signals": r[6], "minutes": r[7], "injection": r[8] })).collect();
        v["rows"] = json!(rows);
        v.as_object_mut().map(|o| o.remove("columns"));
    }
    v
}

/// Prints, and stops without fuss when whatever reads the output has seen enough.
fn say(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = std::io::Write::write_all(&mut out, text.as_bytes()).and_then(|_| std::io::Write::flush(&mut out));
}

/// Where a project's file names start from.
fn folder_of(file: &str) -> &std::path::Path {
    std::path::Path::new(file).parent().unwrap_or(std::path::Path::new("."))
}

fn usage(why: &str) -> ! {
    eprintln!("isocratic: {}. Try isocratic --help", session::tidy(why));
    exit(2)
}
