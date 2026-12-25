//! What lies in a folder of runs, and what each run probably is.
use crate::names::{dose, Dose};
use crate::session::{tidy, trouble, Session, RUNS, RUN_FOLDERS};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Most names to look at in one folder.
const NAMES: usize = 5000;

// Names -----------------------------------------------------------------

/// Whole words of a name, as a person reads them: "STD1_5ugmL" is std, 1, 5, ug, ml.
fn words(name: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let (mut last, mut letters) = (' ', 0);
    for c in name.chars() {
        // A lone letter stays with its number, so "L4" and "A1" are one word.
        let split = c.is_ascii_digit() && last.is_alphabetic() && letters > 1 || c.is_alphabetic() && (last.is_ascii_digit() || last == '.');
        if c.is_alphanumeric() || c == '.' && last.is_ascii_digit() || c == ',' && last.is_ascii_digit() {
            if split || out.is_empty() || !(last.is_alphanumeric() || last == '.' || last == ',') { out.push(String::new()) }
            out.last_mut().unwrap().push(c);
        }
        letters = if c.is_alphabetic() { if split { 1 } else { letters + 1 } } else { 0 };
        last = c;
    }
    out
}

pub struct Guess {
    pub role: &'static str,
    pub amount: Option<f64>,
    pub unit: Option<String>,
    pub why: String,
}

/// What a run is for, read from its name, by the same rules as the app. It says only what the name
/// says: a standard without an amount stays without one, and "Tablet 200 mg" is a sample.
pub fn guess(name: &str) -> Guess {
    let stem = match name.rsplit_once('.') { Some((a, b)) if !a.is_empty() && b.len() <= 5 && !b.is_empty() && b.chars().all(|c| c.is_ascii_alphabetic()) => a, _ => name };
    let w = words(stem);
    let has = |list: &[&str]| w.iter().find(|x| { let bare = x.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',').to_lowercase(); list.contains(&bare.as_str()) }).cloned();
    let spiked = has(&["spike", "spiked", "fortified", "recovery"]);
    let blank = has(&["blank", "blk", "diluent"]).or_else(|| {
        let only: Vec<String> = w.iter().filter(|x| !x.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')).map(|x| x.to_lowercase()).collect();
        let only = only.join(" ");
        ["solvent", "meoh", "methanol", "acetonitrile", "acn", "water", "h2o", "h 2 o", "mobile phase", "buffer"].contains(&only.as_str()).then_some(only)
    });
    if let Some(b) = blank.filter(|_| spiked.is_none()) {
        return Guess { role: "blank", amount: None, unit: None, why: format!("name says {b}") };
    }
    let check = has(&["qc", "qcs", "check", "ccv", "icv", "control", "lqc", "mqc", "hqc"]);
    let standard = has(&["std", "stds", "standard", "standards", "cal", "calib", "calibration", "calibrator", "level", "lvl"]);
    let sample = has(&["sample", "samples", "unknown", "unk"]);
    let found = dose(stem, check.is_some() || standard.is_some());
    let (role, why) = match (&spiked.or(sample.filter(|_| check.is_none() && standard.is_none())), &check, &standard, &found) {
        (Some(x), ..) => ("unknown", format!("name says {x}")),
        (_, Some(x), ..) => ("check", format!("name says {x}")),
        (_, _, Some(x), _) => ("standard", format!("name says {x}")),
        (.., Dose { amount: Some((a, u)), .. }) => ("standard", format!("name states {a} {u}")),
        (.., Dose { strength: true, .. }) => ("standard", "name states more than one amount".into()),
        _ => ("unknown", "name says nothing else".into()),
    };
    let (amount, unit) = found.amount.filter(|_| role != "unknown").unzip();
    let why = match found.doubt.filter(|_| role != "unknown") { Some(d) => format!("{why}, but \"{d}\" is not clear, so no amount is taken from it"), None => why };
    Guess { role, amount, unit, why }
}

/// Orders names as a person would: 5 before 10.
pub fn counted(name: &str) -> Vec<(u8, u64, String)> {
    let mut out: Vec<(u8, u64, String)> = vec![];
    for c in name.to_lowercase().chars() {
        match (c.to_digit(10), out.last_mut()) {
            (Some(d), Some((0, n, _))) => *n = n.saturating_mul(10).saturating_add(d as u64),
            (Some(d), _) => out.push((0, d as u64, String::new())),
            (None, Some((1, _, s))) => s.push(c),
            (None, _) => out.push((1, 0, c.into())),
        }
    }
    out
}

/// The part a run plays: as the file says, or else by the name of its sample or its file.
pub fn part(sample: &str, file: &str, said: &Value) -> Guess {
    let from_sample = guess(sample);
    // The name of the file helps out where the sample's says nothing.
    let g = if from_sample.role == "unknown" && from_sample.why.ends_with("else") { guess(file) } else { from_sample };
    match said.as_str().filter(|x| *x != "sample" && *x != g.role) {
        Some(role) => Guess { role: ["standard", "check", "blank"].into_iter().find(|x| *x == role).unwrap_or("unknown"), why: "the file says so".into(), ..g },
        None => g,
    }
}

// The folder ------------------------------------------------------------

/// The files a person or an agent named. A folder stands for the runs inside it, in the order of
/// their names, 2 before 10: a drift from run to run shows only in the right order.
pub fn expand(from: &[String]) -> Result<Vec<String>, String> {
    let ends = |p: &Path, list: &[&str]| p.extension().is_some_and(|x| list.iter().any(|e| x.eq_ignore_ascii_case(e)));
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = vec![];
    for one in from {
        let path = Path::new(one);
        if !path.is_dir() || ends(path, &RUN_FOLDERS) {
            out.push(one.clone());
            continue;
        }
        let mut inside: Vec<PathBuf> = std::fs::read_dir(path).map_err(|e| format!("{one}: {}", trouble(&e)))?.flatten().map(|e| e.path()).filter(|p| (ends(p, &RUNS) || ends(p, &RUN_FOLDERS)) && !name(p).starts_with('.')).collect();
        inside.sort_by_cached_key(|p| (counted(&name(p)), name(p)));
        if inside.is_empty() {
            return Err(format!("{one}: no run inside that this version can read"));
        }
        out.extend(inside.into_iter().map(|p| p.to_string_lossy().into_owned()));
    }
    Ok(out)
}

pub fn read(s: &mut Session, a: &Value) -> Result<Value, String> {
    let folder = a["folder"].as_str().unwrap_or(".");
    let home = Path::new(folder);
    if !home.is_dir() {
        return Err(if home.exists() { format!("{}: this is a file, not a folder. {}", tidy(folder), s.instead("read_run", "read")) } else { format!("{}: there is no such folder", tidy(folder)) });
    }
    if home.extension().is_some_and(|x| x.eq_ignore_ascii_case("d") || x.eq_ignore_ascii_case("raw")) {
        return Err(format!("{}: this folder is one run. {}", tidy(folder), s.instead("read_run", "read")));
    }
    let most = a["most"].as_f64().unwrap_or(100.0) as usize;
    let mut names: Vec<PathBuf> = std::fs::read_dir(home).map_err(|e| format!("{folder}: {}", trouble(&e)))?.flatten().map(|e| e.path()).take(NAMES + 1).collect();
    let cut = names.len() > NAMES;
    names.truncate(NAMES);
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    names.retain(|p| !name(p).starts_with('.'));
    names.sort_by_cached_key(|p| counted(&name(p)));
    let end = |p: &Path| p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (mut runs, mut projects, mut folders, mut other) = (vec![], vec![], vec![], 0);
    for p in names {
        match (p.is_dir(), end(&p).as_str()) {
            (true, e) if RUN_FOLDERS.contains(&e) => runs.push(p),
            (true, _) => folders.push(name(&p)),
            (false, "isocratic") => projects.push(name(&p)),
            (false, e) if RUNS.contains(&e) => runs.push(p),
            _ => other += 1,
        }
    }
    // An archive stands for every injection in it that holds something.
    let mut all: Vec<(PathBuf, Value)> = vec![];
    for p in runs {
        let list = if all.len() < most { s.inside(&p.to_string_lossy()).ok().flatten() } else { None };
        match list {
            Some(v) => all.extend(v["injections"].as_array().into_iter().flatten().filter(|i| i["note"].is_null()).map(|i| (p.clone(), i["injection"].clone()))),
            None => all.push((p, Value::Null)),
        }
    }
    let several = all.iter().any(|x| !x.1.is_null());
    let (total, mut rows, mut bad, mut notes, mut seen) = (all.len(), vec![], vec![], Vec::<(String, Vec<String>)>::new(), Vec::<(String, String)>::new());
    for (n, (p, injection)) in all.iter().take(most).enumerate() {
        s.step(n, total.min(most))?;
        // Every run is let go again, or a large folder would fill the memory.
        s.fresh();
        s.injection = injection.clone();
        let r = match s.open(&p.to_string_lossy()) {
            Ok(r) => r,
            Err(e) => { bad.push(json!([name(p), e.replace(&*p.to_string_lossy(), "").trim_start_matches(": ")])); continue }
        };
        let within = |p: &Path| if injection.is_null() { name(p) } else { format!("{} injection {injection}", name(p)) };
        let (file, sample) = (name(p), r["sample"].as_str().unwrap_or("").to_string());
        let g = part(&sample, &file, &r["hints"]["role"]);
        let signals: Vec<&Value> = r["signals"].as_array().into_iter().flatten().collect();
        let first = signals.first().copied().unwrap_or(&Value::Null);
        let same = sample == file || file.strip_suffix(&format!(".{}", end(p))).is_some_and(|f| f == sample);
        rows.push(json!([file, if same { Value::Null } else { json!(sample) }, g.role, g.amount, g.unit, g.why, signals.len(), if first["measured_in"] != "min" { Value::Null } else { crate::brief::sig(&json!((first["end_min"].as_f64().unwrap_or(0.0) * 100.0).round() / 100.0)) }]));
        if several { rows.last_mut().and_then(Value::as_array_mut).into_iter().for_each(|r| r.push(injection.clone())) }
        if let Some(u) = first["measured_in"].as_str().filter(|u| *u != "min") { notes.push((format!("measured in {u}, not in minutes, up to {} {u}", crate::brief::sig(&first["end_min"])), vec![within(p)])) }
        for n in r["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            match notes.iter_mut().find(|(t, _)| t == n) { Some((_, l)) => l.push(within(p)), None => notes.push((n.into(), vec![within(p)])) }
        }
        let hash = format!("{} {injection}", r["sha256"].as_str().unwrap_or(""));
        match seen.iter().find(|(h, _)| *h == hash) {
            Some((_, first)) => notes.push((format!("holds exactly the same data as {first}"), vec![within(p)])),
            None => seen.push((hash, within(p))),
        }
    }
    let units: Vec<&Value> = rows.iter().map(|r| &r[4]).filter(|u| !u.is_null()).collect();
    let mixed = units.iter().any(|u| *u != units[0]);
    let mut o = json!({
        "folder": folder, "runs": total, "columns": ["file", "sample, if not the file name", "role", "amount", "unit", "why", "signals", "minutes"], "rows": rows,
        "not_opened": (total > most).then(|| format!("{} more runs. Pass a larger most", total - most)),
        "could_not_read": bad, "notes": notes.iter().map(|(t, at)| json!({ "text": t, "files": if at.len() > 20 { format!("{} and {} more", at[..20].join(", "), at.len() - 20) } else { at.join(", ") } })).collect::<Vec<_>>(),
        "projects": projects, "folders": &folders[..folders.len().min(50)], "more_folders": (folders.len() > 50).then(|| folders.len() - 50), "other_files": other,
        "names_not_looked_at": cut.then(|| format!("more than {NAMES} names. The rest were left out")),
        "units_differ": mixed.then_some("The amounts are in different units. Bring them to one before calibrating"),
        "roles_are": "guesses from the names",
    });
    if several { o["columns"].as_array_mut().into_iter().for_each(|c| c.push(json!("injection"))) }
    crate::brief::lean(&mut o);
    o["runs"] = json!(total);
    Ok(o)
}

/// The runs of a whole folder for a sequence, with the part each plays read from its name, for a
/// call that names a folder and no runs. What was guessed goes into the answer of that call.
pub fn as_runs(s: &mut Session, p: &mut Value, folder: &str) -> Result<(), String> {
    let v = read(s, &json!({ "folder": folder, "most": 1000 }))?;
    s.fresh();
    if !v["not_opened"].is_null() { return Err(format!("{folder}: more than 1000 runs. List the ones you want in project.runs")) }
    if !v["units_differ"].is_null() { return Err(format!("{folder}: the names state amounts in different units. List the runs in project.runs, with amounts in one unit")) }
    let rows = || v["rows"].as_array().into_iter().flatten();
    if rows().next().is_none() { return Err(format!("{folder}: no run inside that this version can read")) }
    p["runs"] = rows().map(|r| {
        let mut o = json!({ "file": r[0], "role": r[2], "amount": r[3], "injection": r[8] });
        o.as_object_mut().into_iter().for_each(|o| o.retain(|_, x| !x.is_null()));
        o
    }).collect();
    if let Some(unit) = rows().find_map(|r| r[4].as_str()).filter(|_| p["method"]["calibration"]["unit"].is_null()) { p["method"]["calibration"]["unit"] = json!(unit) }
    let named = |role: &str| {
        let all: Vec<String> = rows().filter(|r| r[2] == role).map(|r| format!("{}{}{}", r[0].as_str().unwrap_or(""), r[8].as_u64().map_or(String::new(), |i| format!(" injection {i}")), if r[3].is_null() { String::new() } else { format!(" = {}", r[3]) })).collect();
        if all.len() > 40 { format!("{} and {} more", all[..40].join(", "), all.len() - 40) } else { all.join(", ") }
    };
    // A standard whose name states no amount enters no curve. That is said, with what to do about it.
    let bare = rows().filter(|r| (r[2] == "standard" || r[2] == "check") && r[3].is_null()).count();
    let no_amount = (bare > 0).then(|| format!("{bare} of the standards and checks state no amount with a unit in their name, such as 10 mg per L. List the runs in project.runs, each with its amount"));
    s.guessed = json!({ "note": "Roles and amounts are guesses from the names. Check them and pass them on as guesses. Where a name misleads, list the runs in project.runs", "standards": named("standard"), "checks": named("check"), "blanks": named("blank"), "no_amount": no_amount, "could_not_read": v["could_not_read"] });
    s.guessed.as_object_mut().into_iter().for_each(|o| o.retain(|_, x| !x.is_null() && x != ""));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Among them the names of the forty runs in the study.
    #[test]
    fn names_say_what_a_run_is_for() {
        for (name, role, amount, unit) in [
            ("Standard 25 ppm", "standard", Some(25.0), "ppm"), ("Std 1,000 ppb", "standard", Some(1000.0), "ppb"), ("Caffeine 31,25 ppm.ch", "standard", Some(31.25), "ppm"), ("caf_std_0.5mgL", "standard", Some(0.5), "mg/L"), ("std10ppm", "standard", Some(10.0), "ppm"),
            ("QC-25_ug-mL", "check", Some(25.0), "µg/mL"), ("25uM cal", "standard", Some(25.0), "µM"), ("10 µg/mL", "standard", Some(10.0), "µg/mL"), ("Std 5 ng", "standard", Some(5.0), "ng"),
            ("Tablet 200 mg", "unknown", None, ""), ("Standard 3", "standard", None, ""), ("STD_L4", "standard", None, ""), ("Cal 2.dx", "standard", None, ""),
            ("Tea 5 mm column", "unknown", None, ""), ("5 mM phosphate QC", "check", Some(5.0), "mM"), ("Blank", "blank", None, ""),
            ("Tea 100ppm Sample", "unknown", None, ""), ("Sample std 10 ppm", "standard", Some(10.0), "ppm"), ("MeOH_blank_01", "blank", None, ""), ("MeOH", "blank", None, ""), ("MeOH extract of tea", "unknown", None, ""), ("spiked blank 10 ppm", "unknown", None, ""),
            ("Calcium tablets", "unknown", None, ""), ("Checkerberry", "unknown", None, ""), ("Blankenship 4", "unknown", None, ""), ("25 min gradient", "unknown", None, ""),
            // And the names of the forty runs in the study.
            ("002_STD1_5ugmL_inj1.csv", "standard", Some(5.0), "µg/mL"), ("040_QC3_25ugmL.csv", "check", Some(25.0), "µg/mL"), ("001_Blank.csv", "blank", None, ""), ("013_Lot 200 tablet.csv", "unknown", None, ""), ("std_50ppm.csv", "standard", Some(50.0), "ppm"),
        ] {
            let g = guess(name);
            assert_eq!((g.role, g.amount, g.unit.as_deref().unwrap_or("")), (role, amount, unit), "{name}");
        }
    }

    /// The page is tested with the same list, so both read a name alike.
    #[test]
    fn a_name_says_the_same_here_as_on_the_page() {
        let list: Value = serde_json::from_str(include_str!("../../../apps/web/test/names.json")).unwrap();
        let mut wrong = vec![];
        let mut ask = |name: &str, want: (&str, Option<f64>, Option<&str>)| {
            let g = guess(name);
            if (g.role, g.amount, g.unit.as_deref()) != want { wrong.push(format!("{name}: {} {:?} {:?}, not {want:?}", g.role, g.amount, g.unit)) }
        };
        for x in list["roles"].as_array().unwrap() { ask(x[0].as_str().unwrap(), (x[1].as_str().unwrap(), x[2].as_f64(), x[3].as_str())) }
        for x in list["standards"].as_array().unwrap() { ask(x[0].as_str().unwrap(), ("standard", x[1].as_f64(), x[2].as_str())) }
        for x in list["standards without an amount"].as_array().unwrap() { ask(x.as_str().unwrap(), ("standard", None, None)) }
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert!(guess("Std 5 mg per tablet").why.contains("\"5 mg per tablet\" is not clear"));
        // Hostile names end quickly and quietly.
        for name in ["", " ", "\0", &"1".repeat(5000), &"mg/".repeat(4000), &"1 mg per ".repeat(3000), &"1 000 ".repeat(3000), &",.".repeat(5000), "5 µ", "5 İg", "5 ﬁg", "1 mﬁ", "9 K\u{212a}g"] {
            let t = std::time::Instant::now();
            guess(name);
            assert!(t.elapsed().as_millis() < 500, "{} took too long", name.chars().take(12).collect::<String>());
        }
    }
}
