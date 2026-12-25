//! What the command line takes: every command, its options and its help, in one table. The parser,
//! the help and the shell completions all read from it, so they cannot drift apart.
use crate::{plan, schema::meant, session::tidy, table};
use serde_json::{json, Map, Value};
use std::fmt::Write;

/// What follows an option.
#[derive(Clone, Copy, PartialEq)]
pub enum Takes {
    Nothing,
    Number,
    /// A whole number from 1.
    Count,
    /// The same, or a name.
    CountOrName,
    /// A whole number from 0, or a name.
    PlaceOrName,
    Text,
    /// Text when one is given, otherwise a plain flag.
    MaybeText,
    /// May be given again for more.
    Texts,
    Words(&'static [&'static str]),
}

#[derive(Clone, Copy)]
pub struct Opt {
    pub name: &'static str,
    pub takes: Takes,
    /// What stands for the value in the help.
    pub value: &'static str,
    pub about: &'static str,
}

const fn opt(name: &'static str, takes: Takes, value: &'static str, about: &'static str) -> Opt {
    Opt { name, takes, value, about }
}

const SIGNAL: Opt = opt("signal", Takes::PlaceOrName, "<n or name>", "Which detector signal, from 0");
const INJECTION: Opt = opt("injection", Takes::CountOrName, "<n or name>", "Which run of a file that holds several, from 1");
const TIME_UNIT: Opt = opt("time-unit", Takes::Words(&["minutes", "seconds"]), "<word>", "minutes or seconds, for text that does not say");
const FROM: Opt = opt("from", Takes::Number, "<min>", "Leave out what comes before this time");
const TO: Opt = opt("to", Takes::Number, "<min>", "Leave out what comes after this time");
const WIDTH: Opt = opt("width", Takes::Number, "<min>", "Width at half height of the narrowest peak");
const WIDENING: Opt = opt("widening", Takes::Number, "<v>", "How much wider peaks get per minute, 0 for a gradient");
const SLOPE: Opt = opt("slope", Takes::Number, "<v>", "Slope that starts a peak, per minute");
const MIN_HEIGHT: Opt = opt("min-height", Takes::Number, "<v>", "Smallest height to keep");
const OVERLAP: Opt = opt("overlap", Takes::Words(&["auto", "drop", "fit"]), "<word>", "Merged peaks: auto, drop (cut at the valley) or fit");
const DIPS: Opt = opt("dips", Takes::Nothing, "", "Count what goes below the baseline as peaks");
const VOID: Opt = opt("void", Takes::Number, "<min>", "Void time, for retention factors");
const CSV: Opt = opt("csv", Takes::Nothing, "", "One table for all runs, one row per peak");
const CHANGES: Opt = opt("changes", Takes::Text, "<changes.json>", "Try these changes first. A dash reads the list from stdin");
const SUMMARY: Opt = opt("summary", Takes::Nothing, "", "Short JSON, as the agent tools answer");
const RUN: Opt = opt("run", Takes::Count, "<n>", "Which run of the project, from 1");
const COMPOUND: Opt = opt("compound", Takes::Text, "<name>", "Which compound");

pub struct Command {
    pub name: &'static str,
    /// What it takes, as shown in the help.
    pub usage: &'static str,
    /// One line for the list of commands.
    pub about: &'static str,
    pub options: &'static [Opt],
    /// Fewest and most words after the command.
    pub words: (usize, usize),
    /// Said when a word is missing.
    pub needs: &'static str,
    pub more: &'static str,
    pub examples: &'static [&'static str],
    /// Which part of the list of commands it stands in.
    pub part: &'static str,
}

const MANY: usize = usize::MAX;
const ONE: &str = "One run";
const RUNS: &str = "Many runs";
const KEEP: &str = "To keep or pass on";
const REST: &str = "More";
const MEASURED: &str = "Settings you leave out are measured from the run itself. A run measured in millilitres takes its\noptions in ml too.";

pub const COMMANDS: &[Command] = &[
    Command { name: "peaks", usage: "<files or folders>", about: "Find and measure peaks, in one file or in thousands", part: ONE, words: (1, MANY), needs: "a file or a folder",
        options: &[SIGNAL, INJECTION, FROM, TO, WIDTH, WIDENING, SLOPE, MIN_HEIGHT, OVERLAP, DIPS, VOID, TIME_UNIT, CSV, SUMMARY],
        more: MEASURED, examples: &["isocratic peaks run.cdf", "isocratic peaks run.cdf --from 2 --signal 1", "isocratic peaks data/ --csv > peaks.csv", "curl -s https://example.org/run.csv | isocratic peaks -"] },
    Command { name: "look", usage: "<file or project> [new.png or new.svg]", about: "Draw a run or a peak with its baselines", part: ONE, words: (1, 2), needs: "a file",
        options: &[CHANGES, SIGNAL, INJECTION, FROM, TO, RUN, COMPOUND, opt("peak", Takes::Count, "<n>", "Zoom to this peak, from 1"), opt("panels", Takes::Words(&["both", "full", "baseline"]), "<word>", "both, full (whole height) or baseline (the bottom)"), TIME_UNIT],
        more: "Without a name for the picture it gets the name of the run, in the folder you are in.", examples: &["isocratic look run.cdf", "isocratic look run.cdf --peak 3 figure.svg", "isocratic look project.json --run 5 --compound Caffeine"] },
    Command { name: "read", usage: "<file>", about: "What a file holds: sample, signals, how long", part: ONE, words: (1, 1), needs: "a file", options: &[INJECTION, TIME_UNIT], more: "", examples: &["isocratic read run.D", "isocratic read week.cmbx --injection 8"] },
    Command { name: "trace", usage: "<file or project>", about: "Every point as CSV, or a short trace as JSON", part: ONE, words: (1, 1), needs: "a file", options: &[RUN, SIGNAL, INJECTION, TIME_UNIT, FROM, TO, opt("points", Takes::Count, "<n>", "With --json, about 10 to 2000 points (default 400)")], more: "CSV gives every point. JSON keeps high and low points in the chosen stretch.", examples: &["isocratic trace run.cdf > trace.csv"] },
    Command { name: "spectra", usage: "<file or project>", about: "Does each peak keep one spectrum from front to tail?", part: ONE, words: (1, 1), needs: "a file",
        options: &[RUN, opt("at", Takes::Number, "<min>", "The spectrum at this time, less the background"), opt("nm", Takes::Number, "<nm>", "The peaks as measured at this wavelength"), opt("width", Takes::Number, "<nm>", "How many nm around it to average, 4 if left out"), opt("blank", Takes::Text, "<file>", "A run of the solvent alone, taken away first"), opt("blank-injection", Takes::CountOrName, "<n or name>", "Which injection of the blank, from 1"), FROM, TO, INJECTION],
        more: "For files with diode array spectra.", examples: &["isocratic spectra run.D", "isocratic spectra run.D --nm 280"] },
    Command { name: "compare", usage: "<file>", about: "Our peaks beside the instrument software's", part: ONE, words: (1, 1), needs: "a file", options: &[INJECTION, FROM, TO, WIDTH, WIDENING, SLOPE, MIN_HEIGHT, OVERLAP, DIPS, TIME_UNIT, SUMMARY],
        more: "Works where the instrument software saved a peak table with the run: .D folders, .cdf and\nLabSolutions text.", examples: &["isocratic compare run.D"] },
    Command { name: "folder", usage: "<folder>", about: "The runs in a folder, and what each one probably is", part: RUNS, words: (1, 1), needs: "a folder", options: &[], more: "Standards, checks, blanks and amounts are read from the names. They are guesses.", examples: &["isocratic folder data/"] },
    Command { name: "together", usage: "<files, folders or project>", about: "Which runs differ from the rest, and where", part: RUNS, words: (0, MANY), needs: "files or a folder",
        options: &[SUMMARY, opt("reference", Takes::Texts, "<text>", "Runs that show what is usual: text in their name"), FROM, TO, SIGNAL, TIME_UNIT, opt("no-stretch", Takes::Nothing, "", "Only move runs, never stretch them evenly"), opt("table", Takes::Nothing, "", "Every peak in every run as CSV"), opt("demo", Takes::Nothing, "", "Use the built-in thirty example injections")],
        more: "Lines the runs up in time, in the order of their names. --reference can be given again for more.\nWithout it all samples and checks are the reference. Nothing is judged by fewer than five. Use\n--from to skip the solvent front. In the table an empty cell means not found, not zero.", examples: &["isocratic together data/ --from 1.5", "isocratic together --demo"] },
    Command { name: "diff", usage: "<reference> <run> or <project> --runs <a,b>", about: "One run against another, peak by peak: new, gone, more, less", part: RUNS, words: (0, 2), needs: "two runs",
        options: &[SUMMARY, opt("runs", Takes::Text, "<a,b>", "Two runs of a project, from 1, reference first"), opt("over", Takes::Number, "<percent>", "Smallest change to remark on, 5 if left out"), FROM, TO, SIGNAL, opt("injections", Takes::Text, "<a,b>", "Two runs of one archive, by number from 1 or name"), TIME_UNIT, opt("no-line-up", Takes::Nothing, "", "Compare at the times as recorded"), opt("keep-size", Takes::Nothing, "", "Do not take out a larger or smaller injection"), CSV, opt("demo", Takes::MaybeText, "<name>", "An example pair, such as \"Peptide, heat stress\"")],
        more: "The second run is moved, and stretched evenly, until its peaks lie on those of the first.\nA peak that noise or a larger neighbour could hide is called \"not sure\", never \"gone\".\nWithout files it shows an example peptide.", examples: &["isocratic diff fresh.cdf stressed.cdf", "isocratic diff week.cmbx --injections 3,8 --from 1.5", "isocratic diff --demo \"Seized methamphetamine, two bags\""] },
    Command { name: "process", usage: "<project>", about: "A whole sequence: peaks, calibration, amounts, checks", part: RUNS, words: (1, 1), needs: "a project", options: &[RUN, SUMMARY],
        more: "The exit code is 3 when it ran and some checks failed. How to write a project:\nisocratic help project", examples: &["isocratic help project > project.json", "isocratic process project.json", "isocratic process project.json --run 5"] },
    Command { name: "explain", usage: "<project or file>", about: "How one number came about, and what would move it", part: RUNS, words: (1, 1), needs: "a project or a run",
        options: &[opt("run", Takes::CountOrName, "<n or name>", "Which run: its place from 1, its sample or its file"), COMPOUND, opt("at", Takes::Number, "<min>", "Time of a peak without a name"), SIGNAL, INJECTION, TIME_UNIT, SUMMARY],
        more: "Without --run and --compound, a word for every result.", examples: &["isocratic explain project.json --run \"Filter coffee\" --compound Caffeine"] },
    Command { name: "watch", usage: "<folder>", about: "Measure each new run as it lands in a folder", part: RUNS, words: (1, 1), needs: "a folder",
        options: &[SIGNAL, FROM, TO, WIDTH, WIDENING, SLOPE, MIN_HEIGHT, OVERLAP, DIPS, VOID, TIME_UNIT, CSV, SUMMARY, opt("all", Takes::Nothing, "", "Also measure the runs that are there already")],
        more: "A file counts as finished once it has stopped growing. Stop with Ctrl and C.", examples: &["isocratic watch data/", "isocratic watch data/ --csv > peaks.csv"] },
    Command { name: "plan", usage: "<plan.json>", about: "The next gradient, from two or more runs", part: RUNS, words: (1, 1), needs: "a plan", options: &[SUMMARY], more: "", examples: &["isocratic plan demo", "isocratic plan plan.json"] },
    Command { name: "try", usage: "<file or project> <changes.json>", about: "Preview baseline or method changes without saving", part: RUNS, words: (2, 2), needs: "a run or project and a JSON list of changes", options: &[SIGNAL, INJECTION, TIME_UNIT],
        more: "Use - for changes on standard input. See isocratic schema tool:try_changes.", examples: &["isocratic try demo changes.json"] },
    Command { name: "table", usage: "<project> <amounts, peaks, checks or calibration> [new.csv]", about: "Results as a table, printed or in a new file", part: KEEP, words: (2, 3), needs: "a project, and which table: amounts, peaks, checks or calibration", options: &[CHANGES], more: "", examples: &["isocratic table project.json amounts", "isocratic table project.json checks checks.csv"] },
    Command { name: "report", usage: "<project> [new.html]", about: "Printable report with checks, amounts and chromatograms", part: KEEP, words: (1, 2), needs: "a project", options: &[CHANGES, opt("no-charts", Takes::Nothing, "", "Leave out chromatograms for a smaller file")],
        more: "With no file name, print HTML to standard output. Open it offline to print or save as PDF.", examples: &["isocratic report demo review.html", "isocratic report project.json --no-charts"] },
    Command { name: "export", usage: "<file or project> <new file>", about: "For Excel (.xlsx), scripts (.csv) and other software (.cdf)", part: KEEP, words: (2, 2), needs: "a run or a project, and a name for the new file",
        options: &[SIGNAL, INJECTION, FROM, TO, WIDTH, WIDENING, SLOPE, MIN_HEIGHT, OVERLAP, DIPS, VOID, TIME_UNIT], more: "The ending says what it becomes: .xlsx with live formulas, .csv with one row per run and compound,\nor .cdf (AIA/ANDI), one file per run. The options are for a single run. A project has its own.", examples: &["isocratic export project.json results.xlsx", "isocratic export run.ch run.cdf"] },
    Command { name: "save", usage: "<project> <new.isocratic>", about: "One sealed file with every run inside, for the app", part: KEEP, words: (2, 2), needs: "a project, and a name for the new file", options: &[CHANGES], more: "", examples: &["isocratic save project.json new.isocratic"] },
    Command { name: "verify", usage: "<project>", about: "Was a saved project changed outside Isocratic?", part: KEEP, words: (1, 1), needs: "a saved project", options: &[], more: "", examples: &["isocratic verify new.isocratic"] },
    Command { name: "demo", usage: "", about: "Work the built-in example sequence through", part: REST, words: (0, 0), needs: "", options: &[RUN, SUMMARY], more: "\"demo\" also stands for a project: isocratic explain demo", examples: &["isocratic demo", "isocratic demo --run 9"] },
    Command { name: "schema", usage: "[command or tool:name]", about: "Commands, options and exit codes as JSON", part: REST, words: (0, 1), needs: "", options: &[], more: "Use tool:name for one tool and its argument schema.", examples: &["isocratic schema", "isocratic schema tool:process_sequence"] },
    Command { name: "call", usage: "<tool> [arguments.json]", about: "Call one agent tool and print its JSON answer", part: REST, words: (1, 2), needs: "a tool name", options: &[], more: "Omit the file for an empty object. Use - to read JSON from standard input.", examples: &["isocratic call run_demo", "isocratic call process_sequence -"] },
    Command { name: "mcp", usage: "", about: "Serve the same tools to an agent", part: REST, words: (0, 0), needs: "", options: &[], more: "Speaks the Model Context Protocol over standard input and output. An agent program starts it.\nTyped by hand it only waits.", examples: &["claude mcp add isocratic -- isocratic mcp", "codex mcp add isocratic -- isocratic mcp", "isocratic help skill"] },
    Command { name: "completions", usage: "<bash, zsh, fish or powershell>", about: "Let the Tab key finish commands", part: REST, words: (1, 1), needs: "the name of your shell: bash, zsh, fish or powershell", options: &[], more: "Prints a script. Put it where your shell looks for such scripts, or load it at the start.",
        examples: &["echo 'eval \"$(isocratic completions zsh)\"' >> ~/.zshrc", "echo 'eval \"$(isocratic completions bash)\"' >> ~/.bashrc", "isocratic completions fish > ~/.config/fish/completions/isocratic.fish", "isocratic completions powershell >> $PROFILE"] },
];

/// Words people try, and the command that does it.
const ALSO: [(&str, &str); 22] = [
    ("open", "peaks"), ("integrate", "peaks"), ("measure", "peaks"), ("info", "read"), ("doctor", "read"), ("identify", "read"), ("plot", "look"), ("draw", "look"), ("show", "look"), ("view", "look"), ("figure", "look"),
    ("ls", "folder"), ("list", "folder"), ("dir", "folder"), ("convert", "export"), ("csv", "trace"), ("calibrate", "process"), ("quantify", "process"), ("run", "process"), ("check", "verify"), ("gradient", "plan"), ("server", "mcp"),
];

pub fn command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// This is the parser's own table. Keep the full tool schemas behind a name so
/// a caller need not read every project field just to discover a command.
pub fn catalog(topic: &str) -> Result<Value, String> {
    let describe = |c: &Command| {
        let mut options: Vec<Value> = c.options.iter().map(|o| {
            let mut v = match o.takes {
                Takes::Nothing => json!({"type":"boolean"}),
                Takes::Number => json!({"type":"number"}),
                Takes::Count => json!({"type":"integer","minimum":1}),
                Takes::CountOrName => json!({"type":["integer","string"],"minimum":1}),
                Takes::PlaceOrName => json!({"type":["integer","string"],"minimum":0}),
                Takes::Text => json!({"type":"string"}),
                Takes::MaybeText => json!({"type":["boolean","string"],"optional_value":true}),
                Takes::Texts => json!({"type":"string","repeatable":true}),
                Takes::Words(list) => json!({"type":"string","enum":list}),
            };
            if o.name == "points" { v["minimum"] = json!(10); v["maximum"] = json!(2000) }
            v["name"] = json!(format!("--{}", o.name));
            v["description"] = json!(o.about);
            v
        }).collect();
        if supports_json(c) { options.push(json!({"name":"--json","type":"boolean","description":"Print JSON"})) }
        if output_option(c) { options.push(json!({"name":"--output","aliases":["-o","--out"],"type":"string","description":"Name of the new file"})) }
        json!({"name":c.name,"usage":c.usage,"description":c.about,"options":options,
            "min_args":c.words.0,"max_args":(c.words.1 != MANY).then_some(c.words.1),
            "examples":c.examples,"notes":c.more})
    };
    if !topic.is_empty() {
        if let Some(t) = topic.strip_prefix("tool:") {
            return crate::tools::listed().into_iter().find(|v| v["name"] == t)
                .ok_or_else(|| format!("no tool named {t}. Run isocratic schema for the list"));
        }
        return command(topic).map(describe).ok_or_else(|| unknown(topic));
    }
    Ok(json!({
        "schema_version":1, "version":isocratic_core::VERSION,
        "commands":COMMANDS.iter().map(describe).collect::<Vec<_>>(),
        "help":{"usage":"help [command | project | files | scripts | skill]","aliases":["--help","-h","-?","/?"]},
        "version_command":{"name":"version","aliases":["--version","-V","-v"]},
        "exit_codes":{"0":"success","1":"operation or input failed","2":"usage error","3":"process completed with failed checks"},
        "tools":crate::tools::TOOLS.iter().map(|t| t.name).collect::<Vec<_>>(),
        "tool_schema":"isocratic schema tool:<name>",
        "table_kinds":table::KINDS,
        "stdin":"Use - for one run, project, plan, change list or tool argument object. Relative paths start in the working directory.",
        "stdout":"JSON is one object, or one per run for peaks and watch. --summary implies JSON."
    }))
}

fn output_option(c: &Command) -> bool {
    c.usage.contains("[new") || c.usage.contains("<new")
}

/// What to say about a command that does not exist.
pub fn unknown(name: &str) -> String {
    let also = ALSO.iter().find(|a| a.0.eq_ignore_ascii_case(name)).map(|a| format!(" Did you mean \"{}\"?", a.1));
    format!("there is no command \"{}\".{} isocratic help lists them all", tidy(name), also.unwrap_or_else(|| meant(name, COMMANDS.iter().map(|c| c.name))))
}

// Taking the words apart -------------------------------------------------

pub struct Asked {
    pub words: Vec<String>,
    /// The options by name, with "_" for "-", as the tools for agents call them.
    pub flags: Value,
    pub json: bool,
}

fn supports_json(c: &Command) -> bool {
    !matches!(c.name, "mcp" | "completions")
}

pub fn parse(c: &Command, args: &[String]) -> Result<Asked, String> {
    let (mut words, mut flags, mut json) = (vec![], Map::new(), false);
    let mut output = None;
    let mut args = args.iter().peekable();
    let mut plain = false;
    while let Some(a) = args.next() {
        // One dash alone is standard input.
        if plain || !a.starts_with('-') || a == "-" {
            words.push(a.clone());
            continue;
        }
        if a == "--" {
            plain = true;
            continue;
        }
        let (name, mut given) = match a.strip_prefix("--").and_then(|n| n.split_once('=')) {
            Some((n, v)) => (n.to_string(), Some(v.to_string())),
            None => (a.trim_start_matches('-').to_string(), None),
        };
        if a == "--json" {
            json = true;
            continue;
        }
        // Many programs name the new file this way.
        if ["-o", "--out", "--output"].contains(&a.as_str()) && output_option(c) {
            if output.is_some() { return Err("give just one output file".into()) }
            output = Some(args.next().filter(|v| !v.starts_with("--") && !v.is_empty()).cloned().ok_or(format!("{a} needs the name of the new file"))?);
            continue;
        }
        let Some(o) = c.options.iter().find(|o| a.starts_with("--") && o.name == name) else {
            let all = || COMMANDS.iter().flat_map(|c| c.options).map(|o| o.name);
            return Err(if a.starts_with("--") && all().any(|o| o == name) {
                format!("--{name} does nothing here. {} takes {}", c.name, if c.options.is_empty() { "no options but --json".into() } else { c.options.iter().map(|o| format!("--{}", o.name)).collect::<Vec<_>>().join(", ") })
            } else {
                format!("there is no option {}.{}", tidy(a.split('=').next().unwrap_or(a)), meant(&name, c.options.iter().map(|o| o.name)).replace('"', "").replace("mean ", "mean --"))
            });
        };
        let key = format!("--{name}");
        if o.takes == Takes::Nothing {
            if given.is_some() { return Err(format!("{key} takes no value")) }
            flags.insert(name.replace('-', "_"), json!(true));
            continue;
        }
        if o.takes == Takes::MaybeText {
            if given.is_none() {
                if let Some(next) = args.peek() {
                    if !next.is_empty() && !next.starts_with("--") && next.as_str() != "-" {
                        given = Some(args.next().cloned().unwrap_or_default());
                    }
                }
            }
            if given.as_deref().is_none_or(str::is_empty) {
                flags.insert(name.replace('-', "_"), json!(true));
                continue;
            }
        }
        if given.is_none() { given = args.next().cloned() }
        let value = given.filter(|v| !v.is_empty() && !v.starts_with("--")).ok_or(format!("{key} needs a value: {key} {}", o.value))?;
        let number = value.parse::<f64>().ok().filter(|v| v.is_finite());
        let whole = number.filter(|v| v.fract() == 0.0 && v.abs() < 1e9);
        let value = match (o.takes, number) {
            (Takes::Number, Some(n)) => json!(n),
            (Takes::Number, None) => return Err(format!("{key} needs {}, not \"{}\"", if name == "at" { "a time" } else { "a number" }, tidy(&value))),
            (Takes::Count | Takes::CountOrName, Some(_)) if whole.is_some_and(|n| n >= 1.0) => json!(whole.unwrap_or(1.0) as u64),
            (Takes::Count, _) => return Err(format!("{key} needs a whole number from 1, not \"{}\"", tidy(&value))),
            (Takes::CountOrName, Some(_)) => return Err(format!("{key} is a number from 1, or a name")),
            // Below zero goes on to the engine, which says what signals there are.
            (Takes::PlaceOrName, Some(n)) => whole.map_or(json!(n), |w| json!(w as i64)),
            (Takes::Words(list), _) if !list.contains(&value.as_str()) => return Err(format!("{key} is {}, not \"{}\"", spoken(list), tidy(&value))),
            (Takes::MaybeText, _) => json!(value),
            (Takes::Texts, _) => {
                let mut all = flags.remove(&name.replace('-', "_")).unwrap_or(json!([]));
                all.as_array_mut().into_iter().for_each(|l| l.push(json!(value)));
                all
            }
            _ => json!(value),
        };
        flags.insert(name.replace('-', "_"), value);
    }
    words.extend(output);
    if matches!(c.name, "call" | "schema" | "try") { json = true }
    if json && !supports_json(c) { return Err(format!("{} does not take --json", c.name)) }
    if flags.contains_key("summary") { json = true }
    if flags.contains_key("demo") && !words.is_empty() {
        return Err("choose example data with --demo or give real files without --demo".into());
    }
    if c.name == "diff" && words.is_empty() && (flags.contains_key("injections") || flags.contains_key("runs")) {
        return Err("give the archive with --injections or the project with --runs".into());
    }
    if json && (flags.contains_key("csv") || flags.contains_key("table")) {
        return Err("choose one output format, CSV or JSON".into());
    }
    if c.name == "trace" {
        if !json && ["from", "to", "points"].iter().any(|k| flags.contains_key(*k)) {
            return Err("add --json for a shorter trace, or omit --from, --to and --points for all points as CSV".into());
        }
        if flags.get("points").and_then(Value::as_u64).is_some_and(|n| !(10..=2000).contains(&n)) {
            return Err("--points takes a whole number from 10 to 2000".into());
        }
    }
    if flags.contains_key("blank_injection") && !flags.contains_key("blank") {
        return Err("--blank-injection needs --blank <file>".into());
    }
    if words.len() < c.words.0 {
        return Err(format!("{} needs {}: isocratic {} {}", c.name, c.needs, c.name, c.usage));
    }
    if words.len() > c.words.1 {
        // A name with spaces falls apart unless it is quoted.
        let whole = words.join(" ");
        return Err(if std::path::Path::new(&whole).exists() {
            in_quotes(&whole)
        } else if c.words.1 == 0 {
            format!("{} takes nothing after it", c.name)
        } else {
            format!("{} takes {}, and here are {}: {}. A name with spaces needs quotes around it", c.name, if c.words.1 == 1 { "one name".into() } else { format!("at most {}", c.words.1) }, words.len(), tidy(&words.iter().take(4).cloned().collect::<Vec<_>>().join(", ")))
        });
    }
    Ok(Asked { words, flags: Value::Object(flags), json })
}

pub fn in_quotes(whole: &str) -> String {
    format!("this name has spaces in it, so put quotes around it: \"{}\"", tidy(whole))
}

fn spoken(list: &[&str]) -> String {
    match list { [first @ .., last] if !first.is_empty() => format!("{} or {last}", first.join(", ")), _ => list.join("") }
}

// Help -------------------------------------------------------------------

/// Few enough lines for a small window.
pub fn short() -> String {
    let mut t = "isocratic opens, measures and checks chromatography data\n  isocratic run.cdf        finds and measures its peaks\n  isocratic data/          lists the runs in a folder\n".to_string();
    for part in [ONE, RUNS, KEEP, REST] {
        let _ = writeln!(t, "\n{part}");
        for c in COMMANDS.iter().filter(|c| c.part == part) { let _ = writeln!(t, "  {:<12} {}", c.name, c.about); }
    }
    t + "\nisocratic help peaks     options and examples of a command\nisocratic help files     which files it opens\nisocratic help project   how to describe a sequence, with one to start from\nisocratic help scripts   JSON, CSV, exit codes. Agents: isocratic help skill\n"
}

pub fn about(c: &Command) -> String {
    let mut t = format!("isocratic {} {}{}\n\n{}.\n", c.name, c.usage, if c.options.is_empty() { "" } else { " [options]" }, c.about);
    if !c.more.is_empty() { let _ = writeln!(t, "{}{}", c.more, if c.more.ends_with(['.', ':']) { "" } else { "." }); }
    t.push('\n');
    let shown = |o: &Opt| format!("--{} {}", o.name, o.value);
    for o in c.options { let _ = writeln!(t, "  {:<26} {}", shown(o), o.about); }
    if output_option(c) { let _ = writeln!(t, "  {:<26} Name of the new file", "-o, --out, --output"); }
    if supports_json(c) { let _ = writeln!(t, "  {:<26} For programs: JSON", "--json"); }
    if !c.examples.is_empty() { let _ = writeln!(t, "\nFor example\n{}", c.examples.iter().map(|e| format!("  {e}")).collect::<Vec<_>>().join("\n")); }
    if c.name == "peaks" { t += "\nA single dash reads the run from standard input.\n" }
    t
}

/// What an agent is told to do with this program. A person copies it to where their agent reads.
pub const SKILL: &str = include_str!("../../../docs/skill/SKILL.md");

const FILES: &str = "Isocratic opens these files. The content decides, not the ending of the name.

  Agilent ChemStation, MassHunter GC   .D folder, .ch, .uv
  Agilent OpenLab                      .dx, .rslt, .sirslt
  Agilent EZChrom                      text (.asc)
  Shimadzu LabSolutions                .lcd, .gcd, text
  Thermo Chromeleon 7                  .cmbx, text
  Cytiva UNICORN 6 and 7               exported result (.zip), text
  Waters MassLynx                      .raw folder, also zipped
  Waters Empower                       text
  DataApex Clarity                     .prm
  Mass spectrometers                   .mzML, its chromatograms only
  Any other program                    AIA/ANDI .cdf, CSV, Excel (.xlsx)

A text table has the time in the first column and the signal in the second. If it does not say
whether its times are minutes or seconds, a note says so. Settle it with --time-unit seconds.

If a file does not open, isocratic read <file> says what is wrong with it. How to get data out of
each program: https://github.com/zaydiscold/isocratic/blob/main/docs/get-your-files.md
";

const SCRIPTS: &str = "For scripts

  --json             One JSON object. peaks and watch write one line per run, in the order
                     you named them, folders sorted by name with 2 before 10
  --csv              With peaks and watch: one table for all runs, one row per peak. The columns are
                     always the same. A run without a peak, or that does not open, has a row too
  isocratic table project.json amounts     the same for a sequence
  isocratic trace run.cdf                  every point as it was measured
  --summary          Short JSON, as an agent gets it, for peaks, watch, compare, process, demo,
                     explain, diff, together or plan
  -                  Read a run, project or plan from standard input. Paths start here

Exit codes
  0   Fine
  1   It could not be done. With several runs: at least one could not, the others are there
  2   Wrong usage
  3   process ran, and some checks of the sequence failed

Runs, peaks and hand edits count from 1, signals from 0. Times are in minutes and areas in signal
unit x seconds, unless measured_in says ml. area_unit says it for every run. Errors go to standard
error, with --json also as {\"error\": \"...\"}. The same input gives the same output, byte for byte.
No colours, ever. An existing file is never replaced.
";

/// The help on one thing, and what goes beside it. An example of a file is the output, and the words
/// about it go to the other channel, so that `isocratic help project > project.json` gives a file
/// that works.
pub fn help(topic: &str, json: bool) -> Result<(String, String), String> {
    let beside = |words: String| if json { String::new() } else { words };
    // For a program the help is data: the same table that `schema` prints, or the text under its name.
    let told = |text: &str| if json { format!("{}\n", json!({ "topic": topic, "text": text })) } else { text.into() };
    Ok(match topic {
        "skill" | "agents" => (told(SKILL), String::new()),
        "project" => (crate::EXAMPLE.into(), beside(format!("\nTo start from this example: isocratic help project > project.json\n{}", crate::ABOUT_PROJECT))),
        "plan" => (plan::EXAMPLE.into(), beside(format!("\nTo start from this example: isocratic help plan > plan.json\nFile names in it start from its own folder. \"try\" is one gradient to look at closely.\n\n{}", command("plan").map(about).unwrap_or_default()))),
        "files" | "formats" => (told(FILES), String::new()),
        "scripts" | "json" | "csv" => (told(SCRIPTS), String::new()),
        name if json => (format!("{}\n", catalog(name)?), String::new()),
        name => (about(command(name).ok_or_else(|| unknown(name))?), String::new()),
    })
}

// Completions ------------------------------------------------------------

/// A script that lets the Tab key finish commands, options and file names.
pub fn completions(shell: &str) -> Result<String, String> {
    let names = || COMMANDS.iter().map(|c| c.name).chain(["help"]).collect::<Vec<_>>().join(" ");
    let options = |c: &Command| c.options.iter().map(|o| format!("--{}", o.name)).chain(supports_json(c).then(|| "--json".into())).collect::<Vec<_>>();
    let words = |c: &Command| match c.name { "table" => table::KINDS.join(" "), "completions" => "bash zsh fish powershell".into(), _ => String::new() };
    let each = |line: &dyn Fn(&Command) -> String| COMMANDS.iter().map(line).collect::<Vec<_>>().join("\n");
    Ok(match shell {
        "bash" => format!("_isocratic() {{\n  local cur=${{COMP_WORDS[COMP_CWORD]}} more=\n  if [ \"$COMP_CWORD\" = 1 ]; then more=\"{}\"\n  else case ${{COMP_WORDS[1]}} in\n{}\n    help) more=\"{} files project scripts skill\";;\n  esac; fi\n  COMPREPLY=($(compgen -W \"$more\" -- \"$cur\") )\n  [ \"${{cur#-}}\" = \"$cur\" ] && while IFS= read -r f; do COMPREPLY+=(\"$f\"); done < <(compgen -f -- \"$cur\")\n}}\ncomplete -o filenames -F _isocratic isocratic\n", names(), each(&|c| format!("    {}) more=\"{} {}\";;", c.name, options(c).join(" "), words(c))), names()),
        "zsh" => format!("#compdef isocratic\n_isocratic() {{\n  if (( CURRENT == 2 )); then\n    local -a all=({})\n    _describe command all\n    _files\n    return\n  fi\n  local -a more\n  case $words[2] in\n{}\n    help) compadd {} files project scripts skill; return;;\n  esac\n  if [[ $PREFIX == -* ]]; then compadd -- $more; else compadd -- ${{more:#-*}}; _files; fi\n}}\n(( $+functions[compdef] )) || {{ autoload -Uz compinit && compinit; }}\ncompdef _isocratic isocratic\n",
            COMMANDS.iter().map(|c| format!("'{}:{}'", c.name, c.about.replace('\'', "").replace(':', " "))).collect::<Vec<_>>().join(" "), each(&|c| format!("    {}) more=({} {});;", c.name, options(c).join(" "), words(c))), names()),
        "fish" => format!("complete -c isocratic -n __fish_use_subcommand -a help -d 'Help on a command'\n{}\n", each(&|c| {
            let seen = format!("complete -c isocratic -n '__fish_seen_subcommand_from {}'", c.name);
            let mut t = format!("complete -c isocratic -n __fish_use_subcommand -a {} -d '{}'", c.name, c.about.replace('\'', ""));
            if supports_json(c) { let _ = write!(t, "\n{seen} -l json -d 'For programs'"); }
            for o in c.options { let _ = write!(t, "\n{seen} -l {} -d '{}'{}", o.name, o.about.replace('\'', ""), match o.takes { Takes::Nothing => String::new(), Takes::Words(l) => format!(" -xa '{}'", l.join(" ")), Takes::Text if o.name == "blank" => " -r".into(), _ => " -x".into() }); }
            if !words(c).is_empty() { let _ = write!(t, "\n{seen} -a '{}'", words(c)); }
            t
        })),
        "powershell" | "pwsh" => format!("Register-ArgumentCompleter -Native -CommandName isocratic -ScriptBlock {{\n  param($word, $line, $at)\n  $more = @{{\n{}\n    'help' = '{} files project scripts skill'\n  }}\n  $said = @($line.CommandElements | ForEach-Object {{ \"$_\" }})\n  $list = if ($said.Count -lt 2 -or ($said.Count -eq 2 -and $word)) {{ '{}' }} else {{ $more[$said[1]] }}\n  \"$list\".Split(' ') | Where-Object {{ $_ -and $_ -like \"$word*\" }} | ForEach-Object {{ [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) }}\n}}\n", each(&|c| format!("    '{}' = '{} {}'", c.name, options(c).join(" "), words(c))), names(), names()),
        other => return Err(format!("completions are there for bash, zsh, fish and powershell, not \"{}\"", tidy(other))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(c: &str, args: &[&str]) -> Result<Asked, String> {
        parse(command(c).unwrap(), &args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn words_and_options_are_told_apart() {
        let a = told("peaks", &["a.cdf", "--width=0.1", "--from", "-2", "--json", "--signal", "DAD1 A", "--", "--b.cdf", "-"]).unwrap();
        assert_eq!((a.words.join("|"), a.json), ("a.cdf|--b.cdf|-".into(), true));
        assert_eq!(a.flags, json!({ "width": 0.1, "from": -2.0, "signal": "DAD1 A" }));
        assert_eq!(told("together", &["--reference", "a", "--reference", "b"]).unwrap().flags["reference"], json!(["a", "b"]));
        assert_eq!(told("look", &["a.cdf", "-o", "b.svg"]).unwrap().words, ["a.cdf", "b.svg"]);
        assert_eq!(told("peaks", &["a", "--signal", "1"]).unwrap().flags["signal"].to_string(), "1");
        for (c, args, says) in [("peaks", &["--widht", "1", "a"][..], "Did you mean --width?"), ("peaks", &["a", "--width"], "needs a value"), ("peaks", &["a", "--width", "--csv"], "needs a value"), ("peaks", &["a", "-x"], "no option -x"), ("read", &["a", "--width", "1"], "does nothing here"), ("read", &["a", "b"], "quotes"), ("peaks", &[], "needs a file or a folder"),
            ("peaks", &["a", "--signal", ""], "needs a value"), ("peaks", &["a", "--width", "NaN"], "needs a number"), ("peaks", &["a", "--csv=1"], "takes no value"), ("demo", &["x"], "nothing after it"), ("look", &["a", "--run", "0"], "whole number from 1")] {
            let e = told(c, args).err().unwrap_or_default();
            assert!(e.contains(says), "{c} {args:?}: {e}");
        }
    }

    /// Eighty columns and one screen: the first thing anybody sees must fit a small window.
    #[test]
    fn help_fits_a_small_window() {
        assert!(short().lines().count() <= 40, "{}", short().lines().count());
        for (what, text) in COMMANDS.iter().map(|c| (c.name, about(c))).chain([("short", short()), ("files", FILES.into()), ("scripts", SCRIPTS.into())]) {
            text.lines().for_each(|l| assert!(l.chars().count() <= 100, "{what}: {l}"));
            assert!(!text.contains('\u{2014}'));
        }
        short().lines().for_each(|l| assert!(l.chars().count() <= 80, "{l}"));
        // Whatever the list of other words points to exists, and hides no real command.
        assert!(ALSO.iter().all(|a| command(a.1).is_some() && command(a.0).is_none()));
    }
}
