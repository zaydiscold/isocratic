//! What a person reads at the terminal: the trouble first, then the numbers, in eighty columns.
use crate::{brief, session::{cells, steers}};
use serde_json::{json, Value};
use std::fmt::Write;

const WIDE: usize = 80;

fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> + 'a {
    v[k].as_array().into_iter().flatten()
}
fn text(v: &Value) -> String {
    match v { Value::Null => String::new(), Value::String(s) => s.clone(), other => other.to_string() }
}
fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// A number with so many digits that say something, and no exponent unless it is tiny.
pub fn digits(v: &Value, n: i32) -> String {
    let Some(f) = v.as_f64() else { return text(v) };
    if f == 0.0 { return "0".into() }
    if f.abs() < 1e-4 || f.abs() >= 1e12 { return format!("{f:.*e}", (n - 1).max(0) as usize) }
    format!("{f:.*}", (n - 1 - f.abs().log10().floor() as i32).max(0) as usize)
}
fn places(v: &Value, n: usize) -> String {
    v.as_f64().map_or(text(v), |f| { let f = if f.abs() < 0.5 / 10f64.powi(n as i32) { 0.0 } else { f }; format!("{f:.n$}") })
}
/// The value of a field that is named after its unit once it leaves the program.
fn time<'a>(v: &'a Value, k: &str) -> &'a Value {
    ["min", "ml", "cv", "ul"].iter().map(|u| &v[format!("{k}_{u}")]).find(|x| !x.is_null()).unwrap_or(&Value::Null)
}

/// Long text in lines that fit. The first starts after `first`, the others under it.
pub fn wrap(first: &str, words: &str, out: &mut String) {
    let gap = cells(first);
    let (mut line, mut used) = (first.to_string(), gap);
    for w in words.split_whitespace() {
        let n = cells(w);
        if used > gap && used + 1 + n > WIDE {
            let _ = writeln!(out, "{}", line.trim_end());
            (line, used) = (" ".repeat(gap), gap);
        }
        if used > gap { line.push(' '); used += 1 }
        line.push_str(w);
        used += n;
    }
    let _ = writeln!(out, "{}", line.trim_end());
}

/// Cuts a name that is too long in the middle, where names differ least.
pub fn fit(s: &str, most: usize) -> String {
    if cells(s) <= most { return s.into() }
    let part = |from: &mut dyn Iterator<Item = char>, room: usize| -> Vec<char> { let mut used = 0; from.take_while(|c| { used += cells(c.encode_utf8(&mut [0; 4])); used <= room }).collect() };
    let end = most / 3;
    let tail = part(&mut s.chars().rev(), end);
    format!("{}…{}", part(&mut s.chars(), most - end - 1).iter().collect::<String>(), tail.iter().rev().collect::<String>())
}

/// A table. The first `keys` columns name the row. When the others do not fit beside each other they
/// go on below, with the names again. A column with nothing in it is left out.
pub fn table(heads: &[&str], keys: usize, rows: &[Vec<String>], out: &mut String) {
    let used: Vec<usize> = (0..heads.len()).filter(|&i| i < 1 || rows.iter().any(|r| !r[i].is_empty())).collect();
    let number = |i: usize| rows.iter().all(|r| r[i].is_empty() || r[i] == "none" || r[i].trim_end_matches('*').parse::<f64>().is_ok());
    let size: Vec<usize> = (0..heads.len()).map(|i| rows.iter().map(|r| cells(&r[i])).max().unwrap_or(0).max(cells(heads[i]))).collect();
    let (names, rest): (Vec<usize>, Vec<usize>) = used.into_iter().partition(|i| *i < keys);
    let base: usize = 2 + names.iter().map(|i| size[*i]).sum::<usize>() + 2 * names.len().saturating_sub(1);
    let mut parts: Vec<Vec<usize>> = vec![vec![]];
    let mut wide = base;
    for i in rest {
        if wide + 2 + size[i] > WIDE && !parts.last().unwrap().is_empty() { parts.push(vec![]); wide = base }
        wide += 2 + size[i];
        parts.last_mut().unwrap().push(i);
    }
    for (k, part) in parts.iter().enumerate() {
        if k > 0 { out.push('\n') }
        let line = |cell: &dyn Fn(usize) -> String| -> String { names.iter().chain(part).map(|&i| { let c = cell(i); let gap = " ".repeat(size[i].saturating_sub(cells(&c))); if number(i) { gap + &c } else { c + &gap } }).collect::<Vec<_>>().join("  ") };
        let _ = writeln!(out, "  {}", line(&|i| heads[i].into()).trim_end());
        for r in rows { let _ = writeln!(out, "  {}", line(&|i| r[i].clone()).trim_end()); }
    }
}

/// Remarks, each once, with the places it holds for.
fn remarks<'a>(title: &str, all: impl Iterator<Item = &'a Value>, places: &str, out: &mut String) {
    let mut first = true;
    for r in all {
        if std::mem::take(&mut first) { let _ = writeln!(out, "\n{title}"); }
        let at = text(&r[places]);
        let word = match places { "at" | "files" => "", "peaks" if at.contains([',', ' ']) => "peaks ", "peaks" => "peak ", _ if at.contains([',', ' ']) => "runs ", _ => "run " };
        // The advice of the short answer is for agents. Here everything is on the screen.
        wrap("  - ", &if at.is_empty() { text(&r["text"]) } else { format!("{} ({word}{at})", text(&r["text"])) }, out);
    }
}

fn line_of(items: &[String]) -> String {
    items.iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join("   ")
}

/// The peaks of one run, for `peaks` and for one run of a sequence.
fn peak_table(r: &Value, out: &mut String) {
    let named = |k: usize| list(r, "amounts").find(|a| a["peak"] == k);
    let rows: Vec<Vec<String>> = list(r, "peaks").enumerate().map(|(k, p)| {
        let a = named(k).unwrap_or(&Value::Null);
        vec![(k + 1).to_string(), fit(&text(&a["compound"]), 18), if a.is_null() { String::new() } else { digits(&brief::amount_of(a), 4) }, places(&p["retention_min"], 3), digits(&p["area"], 5), places(&p["area_percent"], 2), digits(&p["height"], 4), places(&p["resolution"], 2), places(&p["tailing"], 2), places(&p["plates"], 0), places(&p["signal_to_noise"], 0), if p["retention_factor"].is_null() { String::new() } else { places(&p["retention_factor"], 2) }]
    }).collect();
    table(&["#", "compound", "amount", if brief::along(r) == "min" { "time" } else { "volume" }, "area", "area %", "height", "resolution", "tailing", "plates", "S/N", "k"], 2, &rows, out);
}

fn units(r: &Value) -> String {
    format!("{} in {}, areas in {}", if brief::along(r) == "min" { "Times" } else { "Volumes" }, brief::along(r), text(&r["area_unit"]).replace(" x ", " × "))
}

/// `isocratic peaks` for one run. `name` is what the person typed.
pub fn peaks(r: &Value, name: &str) -> String {
    let short = brief::one_file(r);
    let mut out = String::new();
    let sample = text(&r["sample"]);
    let known = std::path::Path::new(name).file_name().is_some_and(|n| n.to_string_lossy().starts_with(&sample));
    let _ = writeln!(out, "{name}\n{}", line_of(&[if known { String::new() } else { sample }, text(&r["signal"])]));
    let n = r["peaks"].as_array().map_or(0, Vec::len);
    if n == 0 {
        out += "No peak stands clear of the noise.\n";
    } else {
        let _ = writeln!(out, "{}. {}\n", plural(n, "peak"), units(r));
        peak_table(r, &mut out);
    }
    remarks("Before you trust these", list(&short, "remarks"), "peaks", &mut out);
    notes(&short, &mut out);
    out
}
fn notes(v: &Value, out: &mut String) {
    let mut first = true;
    for n in list(v, "notes") {
        if std::mem::take(&mut first) { out.push_str("\nAbout the file\n") }
        wrap("  - ", &text(n), out);
    }
}

/// One failed check in words.
pub fn failure(f: &Value) -> String {
    let run = if f["run"].is_null() { text(&f["runs"]).trim_matches(['[', ']']).replace(',', ", ") } else { line_of(&[text(&f["run"]), text(&f["sample"])]).replace("   ", " ") };
    let what = [if run.is_empty() { String::new() } else { format!("Run {run}") }, text(&f["compound"])].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
    let value = digits(&f["value"], 4);
    let (check, limit) = (text(&f["check"]), text(&f["limit"]));
    let said = if check == "Found" { "not found".into() } else { format!("{check}: {value}{}", if limit.is_empty() { String::new() } else { format!(", {limit}") }) };
    if what.is_empty() { said } else { format!("{what}. {said}") }
}

/// A whole sequence. `name` is how to call it again.
pub fn sequence(v: &Value, unit: &str, name: &str) -> String {
    let short = brief::sequence(v, unit);
    let mut out = String::new();
    let count = |role: &str| list(v, "runs").filter(|r| r["role"] == role).count();
    let samples = v["runs"].as_array().map_or(0, Vec::len) - count("standard") - count("check") - count("blank");
    let parts: Vec<String> = [("standard", count("standard")), ("check", count("check")), ("blank", count("blank")), ("sample", samples)].into_iter().filter(|x| x.1 > 0).map(|(w, n)| plural(n, w)).collect();
    let mut verdict = brief::verdict(v);
    if let Some(c) = verdict.get_mut(..1) { c.make_ascii_uppercase() }
    let _ = writeln!(out, "{verdict}.\n{}", parts.join(", "));
    let failed: Vec<&Value> = list(v, "failed_checks").collect();
    if !failed.is_empty() { out += "\nFailed\n" }
    for f in &failed { wrap("  - ", &failure(f), &mut out) }

    // The amounts, with a word on every sample that is not beyond doubt.
    let names: Vec<String> = list(v, "curves").map(|c| text(&c["compound"])).collect();
    if names.is_empty() {
        out += "\nPeaks\n";
        let rows: Vec<Vec<String>> = list(v, "runs").map(|r| vec![text(&r["run"]), fit(&text(&r["sample"]), 40), r["peaks"].as_array().map_or(0, Vec::len).to_string()]).collect();
        table(&["run", "sample", "peaks"], 2, &rows, &mut out);
        out += "\nThe method names no compounds, so there are no amounts.\n";
    } else {
        let _ = writeln!(out, "\nAmounts{}", if unit.is_empty() { String::new() } else { format!(" in {unit}") });
        let (mut why, mut stars): (Vec<(String, Vec<String>)>, bool) = (vec![], false);
        let rows: Vec<Vec<String>> = list(v, "runs").map(|r| {
            // A star at the run says that something is held against this sample.
            let doubt = r["verdict"].is_object() && r["verdict"]["state"] != "usable";
            stars |= doubt;
            let mut row = vec![format!("{}{}", r["run"], if doubt { "*" } else { "" }), fit(&text(&r["sample"]), 28)];
            for a in list(r, "amounts") {
                if !a["amount"].is_null() { row.push(digits(&a["amount"], 4)); continue }
                let said = a["note"].as_str().unwrap_or("no amount");
                let at = format!("run {} {}", r["run"], text(&a["compound"]));
                match why.iter_mut().find(|w| w.0 == said) { Some(w) => w.1.push(at), None => why.push((said.into(), vec![at])) }
                row.push("none".into());
            }
            row
        }).collect();
        // Two long names can differ only in the part that was cut out, so then they get more room.
        let widest = names.iter().map(|n| cells(n)).max().unwrap_or(16);
        let room = (16..=widest.max(16)).find(|w| { let short: std::collections::BTreeSet<String> = names.iter().map(|n| fit(n, *w)).collect(); short.len() == names.iter().collect::<std::collections::BTreeSet<_>>().len() }).unwrap_or(widest);
        let short_names: Vec<String> = names.iter().map(|n| fit(n, room)).collect();
        let mut heads = vec!["run", "sample"];
        heads.extend(short_names.iter().map(String::as_str));
        table(&heads, 2, &rows, &mut out);
        let why: Vec<Value> = why.into_iter().map(|(t, at)| json!({ "text": format!("None: {t}"), "at": if at.len() > 6 { format!("{} and {} more", at[..5].join(", "), at.len() - 5) } else { at.join(", ") } })).collect();
        if stars { out += "\n  * Think about this sample first. The reason stands below\n" } else if !why.is_empty() { out.push('\n') }
        for w in &why { wrap("  ", &format!("{} ({})", text(&w["text"]), text(&w["at"])), &mut out) }
        remarks("Samples to think about", list(&short["samples"], "reasons"), "runs", &mut out);
    }

    let curves: Vec<Vec<String>> = list(&short, "curves").filter(|c| !c["r2"].is_null()).map(|c| vec![fit(&text(&c["compound"]), 24), places(&c["r2"], 6), digits(&c["low"], 3), digits(&c["high"], 3), digits(&c["lod"], 2), digits(&c["loq"], 2)]).collect();
    if !curves.is_empty() {
        out += "\nCalibration\n";
        table(&["compound", "R²", "from", "to", "detection limit", "quantitation limit"], 1, &curves, &mut out);
    }
    let mut said: Vec<(String, Vec<String>)> = vec![];
    for c in list(&short, "curves") {
        for t in [&c["problem"], &c["detection_note"], &c["is"]].into_iter().chain(list(c, "notes")).filter_map(Value::as_str) {
            match said.iter_mut().find(|x| x.0 == t) { Some(x) => x.1.push(text(&c["compound"])), None => said.push((t.into(), vec![text(&c["compound"])])) }
        }
    }
    for (t, of) in said { wrap("  ", &format!("{t} ({})", of.join(", ")), &mut out) }
    let other = &short["other_peaks"];
    if other.is_object() {
        wrap("\n", &format!("Other peaks. {}.", text(&other["about"]).replace("detail run shows them", "isocratic process with --run shows them")), &mut out);
        let rows: Vec<Vec<String>> = list(other, "rows").map(|r| vec![places(&r[0], 3), fit(&text(&r[1]), 30), places(&r[2], 2), text(&r[3]), if r[4] == true { "yes" } else { "" }.into()]).collect();
        table(&[if brief::along(v) == "min" { "time" } else { "volume" }, "in runs", "largest area %", "in run", "also in a blank"], 1, &rows, &mut out);
        if let Some(t) = other["not_listed"].as_str() { wrap("  ", t, &mut out) }
    }
    let repeats: Vec<Vec<String>> = list(&short["repeats"], "rows").map(|g| vec![fit(&text(&g[0]), 24), fit(&text(&g[1]), 24), digits(&g[2], 4), text(&g[3]), places(&g[4], 2), text(&g[5])]).collect();
    if !repeats.is_empty() {
        out += "\nRepeated injections\n";
        table(&["compound", "runs", "mean", "of", "spread %", "limit"], 2, &repeats, &mut out);
    }
    let drift: Vec<&Value> = list(v, "drift").collect();
    if !drift.is_empty() {
        out += "\nDrift of the standards\n";
        for d in drift { wrap("  ", &format!("{}: {}%", text(&d["compound"]), digits(&d["percent"], 3)), &mut out) }
    }
    if v["uniformity"].is_object() {
        let u = &v["uniformity"];
        if let Some(p) = u["problem"].as_str() {
            wrap("\n", &format!("Content uniformity of {}: {}. {p}.", text(&u["compound"]), if u["pass"] == false { "failed" } else { "not judged" }), &mut out);
        } else {
            wrap("\n", &format!("Content uniformity of {}: acceptance value {}, {}.", text(&u["compound"]), digits(&u["acceptance_value"], 4), match u["pass"].as_bool() { Some(true) => "passed", Some(false) => "failed", None => "not judged" }), &mut out);
        }
    }
    for e in list(v, "edits") {
        wrap("\n", &format!("Hand edit {} of run {}: {}.", e["edit"], e["run"], text(&e["did"])), &mut out);
        for w in list(e, "warnings") { wrap("  - ", &text(w), &mut out) }
    }
    remarks("Before you trust these", list(&short, "remarks"), "at", &mut out);
    let mut first = true;
    for t in list(&short, "not_tested") {
        if std::mem::take(&mut first) { out += "\nNot tested\n" }
        wrap("  - ", &text(t), &mut out);
    }
    let target = failed.iter().filter(|f| f["run"].is_number() && f["compound"].is_string()).find(|f| brief::peak_of_check(v, f).is_some() || brief::compound_of_check(v, f));
    if let Some(f) = target {
        let run = &f["run"];
        if let Some((peak, at)) = brief::peak_of_check(v, f) {
            let at = at * 1000.0;
            let at = at.round() / 1000.0;
            let _ = writeln!(out, "\nTo see why:    isocratic explain {name} --run {run} --at {at}\nTo see it:     isocratic look {name} --run {run} --peak {peak}");
        } else {
            let _ = writeln!(out, "\nTo see why:    isocratic explain {name} --run {run} --compound {}\nTo see it:     isocratic look {name} --run {run} --compound {}", crate::quoted(&text(&f["compound"])), crate::quoted(&text(&f["compound"])));
        }
    }
    let _ = writeln!(out, "{}One run:       isocratic process {name} --run 1\nAs a table:    isocratic table {name} amounts", if failed.is_empty() { "\n" } else { "" });
    out
}

/// One run of a sequence with everything known about it.
pub fn one_run(v: &Value, unit: &str, n: usize) -> Result<String, String> {
    let short = brief::run(v, n)?;
    let r = &v["runs"][n - 1];
    let mut out = String::new();
    let _ = writeln!(out, "{}", line_of(&[format!("Run {n}"), text(&r["sample"]), text(&r["file"]), text(&r["signal"]), text(&r["role"]).replace("unknown", "sample")]));
    if r["verdict"].is_object() {
        let state = text(&r["verdict"]["state"]);
        let _ = writeln!(out, "Verdict: {state}");
        for reason in list(&r["verdict"], "reasons") { wrap("  - ", &text(reason), &mut out) }
    }
    let amounts = if unit.is_empty() || list(r, "amounts").next().is_none() { String::new() } else { format!(", amounts in {unit}") };
    let _ = writeln!(out, "{}{amounts}\n", units(r));
    peak_table(r, &mut out);
    let missing: Vec<String> = list(&short, "not_found").map(text).collect();
    if !missing.is_empty() { wrap("\n", &format!("Not found: {}", missing.join(", ")), &mut out) }
    let content: Vec<Vec<String>> = list(&short, "content").map(|c| vec![text(&c["compound"]), digits(&c["content"], 4), places(&c["percent_of_label"], 2), text(&c["sum"])]).collect();
    if !content.is_empty() {
        out += "\nContent\n";
        table(&["compound", "content", "% of label", "sum"], 1, &content, &mut out);
    }
    let checks: Vec<Vec<String>> = list(&short["checks"], "rows").map(|c| vec![fit(&text(&c[0]), 24), text(&c[1]), digits(&c[2], 4), text(&c[3]), if c[4] == true { "passed" } else { "FAILED" }.into()]).collect();
    if !checks.is_empty() {
        out += "\nChecks\n";
        table(&["compound", "check", "value", "limit", ""], 2, &checks, &mut out);
    }
    for p in list(&short, "problems") { wrap("\n", &format!("{}.", text(&p["problem"])), &mut out) }
    let failed: Vec<&Value> = list(v, "failed_checks").collect();
    if !failed.is_empty() {
        out += "\nFailed checks\n";
        for f in &failed { wrap("  - ", &failure(f), &mut out) }
    }
    if short["related"].is_object() || short["related"].is_array() {
        out += "\nImpurities\n";
        out += &crate::session::plain(&short["related"]).lines().map(|l| format!("  {l}\n")).collect::<String>();
    }
    remarks("Before you trust these", list(&short, "remarks"), "peaks", &mut out);
    notes(&short, &mut out);
    Ok(out)
}

/// What a file holds.
pub fn read(v: &Value) -> String {
    let mut out = String::new();
    if v["injections"].is_array() {
        let _ = writeln!(out, "{}\nHolds {}\n", text(&v["file"]), text(&v["holds"]));
        let rows: Vec<Vec<String>> = list(v, "injections").map(|i| vec![text(&i["injection"]), fit(&text(&i["name"]), 50), text(&i["note"])]).collect();
        table(&["#", "name", "note"], 2, &rows, &mut out);
        return out;
    }
    for (name, k) in [("File", "file"), ("Sample", "sample"), ("Injection", "injection"), ("Kind", "format"), ("Method", "method"), ("Operator", "operator"), ("Acquired", "acquired"), ("SHA-256", "sha256")] {
        if !text(&v[k]).is_empty() { wrap(&format!("{name:<10}"), &text(&v[k]), &mut out) }
    }
    for p in list(v, "also") { wrap("Also       ", &text(&p["file"]), &mut out) }
    out += "\nSignals\n";
    let rows: Vec<Vec<String>> = list(v, "signals").map(|s| vec![text(&s["signal"]), fit(&text(&s["name"]), 34), text(&s["units"]), text(&s["points"]), format!("{} to {} {}", places(time(s, "start"), 2), places(time(s, "end"), 2), brief::along(s)), digits(&s["highest"], 4)]).collect();
    table(&["#", "name", "unit", "points", "covers", "highest"], 2, &rows, &mut out);
    for (k, title) in [("marks", "Marks"), ("hints", "The file also says")] {
        let shown = crate::session::plain(&v[k]);
        if !shown.trim().is_empty() { let _ = writeln!(out, "\n{title}"); shown.lines().take(60).for_each(|l| { let _ = writeln!(out, "  {l}"); }); }
    }
    notes(v, &mut out);
    out
}

/// The runs in a folder.
pub fn folder(v: &Value) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}: {}\n", text(&v["folder"]), plural(v["runs"].as_u64().unwrap_or(0) as usize, "run"));
    let rows: Vec<Vec<String>> = list(v, "rows").map(|r| vec![fit(&text(&r[0]), 34), text(&r[8]), fit(&text(&r[1]), 20), text(&r[2]).replace("unknown", "sample"), text(&r[3]), text(&r[4]), if r[7].is_null() { String::new() } else { digits(&r[7], 4) }, text(&r[6])]).collect();
    if !rows.is_empty() {
        table(&["file", "injection", "sample", "probably a", "amount", "unit", "minutes", "signals"], 1, &rows, &mut out);
        out += "\nWhat each one is and its amount are guesses from the names. Check them.\n";
    }
    for (k, t) in [("units_differ", ""), ("not_opened", "Not opened: "), ("names_not_looked_at", "")] {
        if let Some(x) = v[k].as_str() { wrap("", &format!("{t}{}.", x.replace(". Pass a larger most", "")), &mut out) }
    }
    remarks("To know", list(v, "notes"), "files", &mut out);
    let mut first = true;
    for b in list(v, "could_not_read") {
        if std::mem::take(&mut first) { out += "\nCould not be read\n" }
        wrap("  - ", &format!("{}: {}", text(&b[0]), text(&b[1])), &mut out);
    }
    for (k, t) in [("projects", "Projects"), ("folders", "Folders inside, not opened")] {
        let all: Vec<String> = list(v, k).map(text).collect();
        if !all.is_empty() { out.push('\n'); wrap(&format!("{t}: "), &all.join(", "), &mut out) }
    }
    if let Some(n) = v["other_files"].as_u64().filter(|n| *n > 0) { let _ = writeln!(out, "\n{} of another kind.", plural(n as usize, "file")); }
    out
}

/// Our peaks beside those of the instrument software.
pub fn instrument(v: &Value) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}   {}", text(&v["file"]), if brief::along(v) == "min" { "Times in min" } else { "Places in the unit of the run" });
    let short = brief::instrument(v);
    for s in list(&short, "signals") {
        let _ = writeln!(out, "\n{}: {} by the instrument software, {} by us\n", text(&s["signal"]), plural(s["their_peaks"].as_u64().unwrap_or(0) as usize, "peak"), text(&s["our_peaks"]));
        let rows: Vec<Vec<String>> = list(s, "rows").map(|r| vec![places(&r[0], 3), places(&r[1], 2), digits(&r[2], 5), digits(&r[3], 5), places(&r[4], 2), places(&r[5], 2), places(&r[6], 2)]).collect();
        table(&["at", "share %", "their area", "our area", "differs %", "same baseline %", "height %"], 1, &rows, &mut out);
        remarks("To know", list(s, "remarks"), "at", &mut out);
    }
    wrap("\n", "Same baseline: our arithmetic on the baseline of the instrument software. Near zero means that the arithmetic agrees, and any other difference is where the baseline goes.", &mut out);
    out
}

/// What a picture shows, and where it went.
pub fn picture(v: &Value) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Saved {}", text(&v["saved"]));
    if let Some(t) = v["not_found"].as_str().or(v["note"].as_str()) { wrap("", &format!("{t}."), &mut out) }
    let rows: Vec<Vec<String>> = list(v, "rows").map(|r| vec![text(&r[0]), fit(&text(&r[1]), 24), places(&r[2], 3), digits(&r[3], 5), digits(&r[4], 4), digits(&r[5], 4)]).collect();
    if !rows.is_empty() {
        let _ = writeln!(out, "{}\n", units(v));
        table(&["#", "compound", if brief::along(v) == "min" { "time" } else { "volume" }, "area", "height", "amount"], 2, &rows, &mut out);
    }
    if let Some(t) = v["peaks_not_listed"].as_str() { wrap("  ", t, &mut out) }
    if let Some(t) = v["not_drawn"].as_str() { out.push('\n'); wrap("", &format!("{t}."), &mut out) }
    remarks("Before you trust these", list(v, "remarks"), "peaks", &mut out);
    out
}

/// Long lines of an answer in words, folded under their own beginning.
pub fn folded(text: &str) -> String {
    let mut out = String::new();
    for l in text.lines() {
        if cells(l) <= WIDE { out.push_str(l); out.push('\n'); continue }
        wrap(&" ".repeat(l.chars().take_while(|c| *c == ' ').count()), l, &mut out);
    }
    out
}

/// A whole answer with nothing in it that could steer a terminal. Line ends stay.
pub fn safe(text: &str) -> String {
    text.chars().map(|c| if c != '\n' && steers(c) { '\u{FFFD}' } else { c }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_the_digits_that_say_something() {
        for (v, n, want) in [(12345.678, 5, "12346"), (1.23456, 4, "1.235"), (0.00123456, 3, "0.00123"), (0.0, 4, "0"), (-16.2338, 4, "-16.23"), (1.5e-7, 2, "1.5e-7"), (99.996, 4, "100.00")] {
            assert_eq!(digits(&json!(v), n), want);
        }
        assert_eq!(places(&json!(-0.0004), 2), "0.00");
    }

    #[test]
    fn a_wide_table_goes_on_below() {
        let heads: Vec<String> = (0..12).map(|i| format!("compound {i}")).collect();
        let heads: Vec<&str> = heads.iter().map(String::as_str).collect();
        let mut out = String::new();
        table(&heads, 1, &[(0..12).map(|i| format!("{i}.5")).collect()], &mut out);
        assert!(out.lines().all(|l| l.chars().count() <= WIDE), "{out}");
        assert!(out.matches("compound 0").count() > 1 && out.contains("compound 11"), "{out}");
        assert_eq!(fit("a_very_long_name_of_a_run_that_goes_on.cdf", 20).chars().count(), 20);
        // Chinese letters take two places on a terminal, so counting letters would push the rest aside.
        assert_eq!((cells("咖啡 3"), cells("Cafe\u{301}")), (6, 4));
        assert_eq!(fit("咖啡样品标准溶液第三次进样.cdf", 20), "咖啡样品标准…样.cdf");
        let mut out = String::new();
        table(&["name", "area"], 1, &[vec!["咖啡因".into(), "12.5".into()], vec!["Caffeine".into(), "3.25".into()]], &mut out);
        assert_eq!(out, "  name      area\n  咖啡因    12.5\n  Caffeine  3.25\n");
    }
}
