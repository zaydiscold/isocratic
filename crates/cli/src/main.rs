mod mcp;
mod session;

use serde_json::{json, Value};
use session::Session;
use std::process::exit;

const HELP: &str = "isocratic: review and process chromatography data

  isocratic read <file>             What a file holds
  isocratic peaks <file> [options]  Find and measure peaks
      --width <min>  --from <min>  --to <min>  --min-height <v>  --signal <n>
      --overlap <drop|fit>          Cut merged peaks at the valley, or fit a curve to each
  isocratic trace <file>            The trace as CSV
  isocratic process <project.json>  Run a whole sequence: peaks, calibration, amounts, checks
  isocratic compare <run.D|run.cdf> Our peaks beside the instrument software's
  isocratic verify <project.json>   Check the audit trail and the file fingerprints
  isocratic demo                    Process the built-in demo sequence
  isocratic mcp                     Serve these tools to an agent over stdin and stdout

Add --json for machine-readable output. Exit codes: 0 fine, 1 failed, 2 wrong usage.";

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().position(|a| a == "--json").map(|i| args.remove(i)).is_some();
    let mut flags = serde_json::Map::new();
    while let Some(i) = args.iter().position(|a| a.starts_with("--") && a != "--version" && a != "--help") {
        let key = args.remove(i);
        let known = ["--width", "--from", "--to", "--min-height", "--signal"];
        let word = (i < args.len()).then(|| args.remove(i)).unwrap_or_default();
        if key == "--overlap" && ["drop", "fit"].contains(&word.as_str()) {
            flags.insert("overlap".into(), json!(word));
            continue;
        }
        match word.parse::<f64>().ok() {
            Some(v) if known.contains(&key.as_str()) => flags.insert(key[2..].replace('-', "_"), json!(v)),
            _ => usage(&format!("cannot use {key}")),
        };
    }
    let mut s = Session::default();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words[..] {
        ["read", f] => s.open(f),
        ["peaks", f] => s.peaks(f, &Value::Object(flags)),
        ["trace", f] => match s.trace(f, flags.get("signal").and_then(Value::as_f64).unwrap_or(0.0) as usize) {
            Ok(t) => return print!("{t}"),
            Err(e) => Err(e),
        },
        ["process", f] => s.process_file(f),
        ["compare", d] => s.compare(d),
        ["verify", f] => s.verify_file(f),
        ["demo"] => s.demo(),
        ["mcp"] => return mcp::serve(),
        ["--version"] => return println!("isocratic {}", isocratic_core::VERSION),
        [] | ["--help"] | ["help"] => return println!("{HELP}"),
        _ => usage("unknown command"),
    };
    match result {
        Ok(v) if json => println!("{v}"),
        Ok(v) => print!("{}", session::plain(&v)),
        Err(e) => {
            if json { println!("{}", json!({ "error": e })) } else { eprintln!("isocratic: {e}") }
            exit(1)
        }
    }
}

fn usage(why: &str) -> ! {
    eprintln!("isocratic: {why}. Try isocratic --help");
    exit(2)
}
