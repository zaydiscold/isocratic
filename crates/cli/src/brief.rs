//! Short answers. A summary leaves out detail, never trouble: every failed check, warning, flag and
//! note, and whatever could not be measured, is in it or counted with the way to see the rest.
use serde_json::{json, Value};

/// Most rows of one table, and most different remarks, in one answer.
const ROWS: usize = 300;
const CELLS: usize = 2400;
const REMARKS: usize = 60;
const PLACES: usize = 40;

/// A number with six digits that say something. Everything else stays as it is.
pub fn sig(v: &Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => {
            let f: f64 = format!("{:.5e}", n.as_f64().unwrap_or(0.0)).parse().unwrap_or(0.0);
            if f.fract() == 0.0 && f.abs() < 1e15 { json!(f as i64) } else { json!(f) }
        }
        _ => v.clone(),
    }
}

/// Takes out what is empty, all the way down.
pub fn lean(v: &mut Value) {
    if let Some(o) = v.as_object_mut() {
        o.values_mut().for_each(lean);
        // A table without rows says nothing.
        o.retain(|_, x| !(x.is_null() || x.as_array().is_some_and(Vec::is_empty) || x.as_object().is_some_and(|t| t.is_empty() || t.contains_key("columns") && !t.contains_key("rows"))));
    }
}

fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> + 'a {
    v[k].as_array().into_iter().flatten()
}
fn texts<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a str> + 'a {
    list(v, k).filter_map(Value::as_str)
}
/// What a run or a sequence is measured in, as it stands behind a number.
pub fn along(v: &Value) -> &str {
    v["measured_in"].as_str().unwrap_or("min")
}
/// What the areas of a sequence are counted in, when all its runs agree on it.
pub fn area_unit(v: &Value) -> Value {
    let mut all = list(v, "runs").map(|r| &r["area_unit"]);
    all.next().filter(|a| all.all(|b| b == *a)).cloned().unwrap_or(Value::Null)
}
fn word(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// Gives every run its place in the sequence, from 1, wherever a result speaks of it.
pub fn number_runs(v: &mut Value, ids: &[u32]) {
    let place = |id: &Value| id.as_u64().and_then(|i| ids.iter().position(|x| *x as u64 == i)).map_or(Value::Null, |k| json!(k + 1));
    for (k, r) in v["runs"].as_array_mut().into_iter().flatten().enumerate() {
        r["run"] = json!(k + 1);
        r.as_object_mut().map(|o| o.remove("id"));
    }
    for c in v["curves"].as_array_mut().into_iter().flatten() {
        c["points"].as_array_mut().into_iter().flatten().for_each(|p| p["run"] = place(&p["run"]));
    }
    v["problems"].as_array_mut().into_iter().flatten().for_each(|p| p["run"] = place(&p["run"]));
    for g in v["repeats"].as_array_mut().into_iter().flatten() {
        g["runs"].as_array_mut().into_iter().flatten().for_each(|r| *r = place(r));
    }
    for u in v["untested"].as_array_mut().into_iter().flatten() {
        u["run"] = place(&u["run"]);
    }
    if v["uniformity"].is_object() {
        v["uniformity"]["runs"].as_array_mut().into_iter().flatten().for_each(|u| u["run"] = place(&u["run"]));
    }
    // The runs a bracket stands on, and the runs it serves.
    let sides = |b: &mut Value| {
        for k in ["before", "after"] {
            b[k].as_array_mut().into_iter().flatten().for_each(|r| *r = place(r));
        }
        b["runs"].as_array_mut().into_iter().flatten().for_each(|r| *r = place(r));
    };
    for c in v["curves"].as_array_mut().into_iter().flatten() {
        c["brackets"].as_array_mut().into_iter().flatten().for_each(sides);
    }
    for a in v["runs"].as_array_mut().into_iter().flatten().flat_map(|r| r["amounts"].as_array_mut().into_iter().flatten()) {
        if a["bracket"].is_object() { sides(&mut a["bracket"]) }
    }
}

/// Every check of one run: compound, what was checked, and the check itself.
pub fn checks_of(run: &Value) -> Vec<(String, String, Value)> {
    list(run, "checks").map(|c| (word(&c["compound"]).into(), word(&c["check"]).into(), c.clone())).collect()
}

/// Everything that failed, wherever in the result it stands.
pub fn failed_checks(v: &Value) -> Vec<Value> {
    let mut out = vec![];
    for r in list(v, "runs") {
        for c in list(r, "checks").filter(|c| c["pass"] == false) {
            let found = c["check"] == "Found";
            out.push(json!({ "run": r["run"], "sample": r["sample"], "compound": c["compound"], "check": c["check"],
                "value": if found { json!("not found") } else if c["value"].is_null() { json!("could not be measured") } else { sig(&c["value"]) },
                "limit": if found { Value::Null } else { json!(format!("{} {}", if c["at_least"] == true { "at least" } else { "at most" }, sig(&c["limit"]))) } }));
        }
    }
    for c in list(v, "curves").filter(|c| c["pass"] == false) {
        out.push(json!({ "compound": c["compound"], "check": "R2 of the curve", "value": if c["fit"].is_null() { c["problem"].clone() } else { sig(&c["fit"]["r2"]) } }));
    }
    for g in list(v, "repeats").filter(|g| g["pass"] == false) {
        out.push(json!({ "compound": g["compound"], "check": "Spread of repeats, %", "value": sig(&g["rsd_percent"]), "runs": g["runs"] }));
    }
    for d in list(v, "drift").filter(|d| d["pass"] == false) {
        out.push(json!({ "compound": d["compound"], "check": "Drift of the standards, %", "value": sig(&d["percent"]), "limit": format!("at most {}", sig(&d["limit"])) }));
    }
    if v["uniformity"]["pass"] == false {
        out.push(json!({ "compound": v["uniformity"]["compound"], "check": "Content uniformity", "value": if v["uniformity"]["problem"].is_string() { v["uniformity"]["problem"].clone() } else { sig(&v["uniformity"]["acceptance_value"]) }, "limit": if v["uniformity"]["problem"].is_string() { Value::Null } else { json!("at most 15") } }));
    }
    for p in list(v, "problems") {
        out.push(json!({ "run": p["run"], "check": if word(&p["problem"]).starts_with("measured in ") { "Fits the method" } else if word(&p["problem"]).starts_with("holds exactly") { "Data of its own" } else { "Same signal as the standards" }, "value": p["problem"] }));
    }
    out.iter_mut().for_each(lean);
    out
}

pub fn verdict(v: &Value) -> String {
    let (passed, failed) = (v["passed"].as_u64().unwrap_or(0), v["failed"].as_u64().unwrap_or(0));
    match (passed + failed, failed) {
        (0, _) => "Nothing was tested: no standard or check holds a compound of the method".into(),
        (all, 0) => format!("all {all} checks passed"),
        (all, _) => format!("{failed} of {all} checks failed"),
    }
}

/// An amount as one cell: the number, or why there is none.
pub fn amount_of(a: &Value) -> Value {
    match (a["amount"].is_null(), word(&a["note"])) {
        (false, _) => sig(&a["amount"]),
        (true, "") => json!("no amount"),
        (true, note) => json!(note),
    }
}

fn add(all: &mut Vec<(String, Vec<String>)>, text: &str, at: String) {
    match all.iter_mut().find(|(t, _)| t == text) {
        Some((_, l)) => if !l.contains(&at) { l.push(at) },
        None => all.push((text.into(), vec![at])),
    }
}

/// Every remark in a result once, with the places it was made.
pub fn grouped(v: &Value) -> Vec<(String, Vec<String>)> {
    let mut all = vec![];
    for r in list(v, "runs") {
        let n = &r["run"];
        for t in texts(r, "file_notes").chain(texts(r, "notes")) {
            add(&mut all, t, format!("run {n}"));
        }
        let mut named = vec![];
        for a in list(r, "amounts") {
            named.extend(a["peak"].as_u64());
            let name = word(&a["compound"]);
            // Without an amount the note already stands in the table.
            if !a["amount"].is_null() && a["note"].is_string() {
                add(&mut all, word(&a["note"]), format!("run {n} {name}"));
            }
            for t in texts(a, "flags") {
                add(&mut all, t, format!("run {n} {name}"));
            }
            if a["manual"] == true {
                add(&mut all, "set by hand", format!("run {n} {name}"));
            }
        }
        for (k, p) in list(r, "peaks").enumerate().filter(|(k, _)| !named.contains(&(*k as u64))) {
            for t in texts(p, "warnings") {
                add(&mut all, t, format!("run {n} at {:.3} {}", p["retention_min"].as_f64().unwrap_or(0.0), along(r)));
            }
            let _ = k;
        }
        let odd = list(r, "peaks").filter(|p| p["retention_factor"].as_f64().is_some_and(|k| k < 0.0)).count();
        if odd > 0 {
            add(&mut all, "The void time lies after some peaks, so their retention factors are below zero and mean nothing", format!("run {n}, {odd} peaks"));
        }
    }
    all
}

/// "1 to 4, 7" for 1, 2, 3, 4 and 7.
fn ranges(at: &[String]) -> String {
    let mut runs: Vec<(usize, usize)> = vec![];
    for n in at.iter().filter_map(|t| t.parse().ok()) {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == n => *end = n,
            _ => runs.push((n, n)),
        }
    }
    runs.iter().map(|(a, b)| match b - a { 0 => a.to_string(), 1 => format!("{a}, {b}"), _ => format!("{a} to {b}") }).collect::<Vec<_>>().join(", ")
}

/// Remarks as an agent reads them. A long list of places is counted rather than cut in silence.
fn remarks(all: Vec<(String, Vec<String>)>, more: &str) -> Value {
    let rest = all.len().saturating_sub(REMARKS);
    let mut out: Vec<Value> = all.into_iter().take(REMARKS).map(|(t, at)| {
        let extra = at.len().saturating_sub(PLACES);
        let mut places = at[..at.len() - extra].join(", ");
        if extra > 0 { places += &format!(" and {extra} more places. {more}") }
        json!({ "text": t, "at": places })
    }).collect();
    if rest > 0 { out.push(json!({ "text": format!("{rest} more different remarks are not listed here. {more}") })) }
    json!(out)
}

/// What was asked for and could not be tested, each reason once with the runs it concerns.
fn not_tested(v: &Value) -> Vec<String> {
    let mut all = vec![];
    for u in list(v, "untested") {
        add(&mut all, &format!("{}: {}", word(&u["check"]), word(&u["why"])), u["run"].to_string());
    }
    all.into_iter().map(|(t, at)| format!("{t} (run {})", ranges(&at))).collect()
}

/// Which samples can be used. The ones that can are counted, the others are named with the reason.
fn samples(v: &Value) -> Value {
    let judged: Vec<&Value> = list(v, "runs").filter(|r| r["verdict"].is_object()).collect();
    if judged.is_empty() {
        return Value::Null;
    }
    let count = |s: &str| judged.iter().filter(|r| r["verdict"]["state"] == s).count();
    let mut why = vec![];
    // Compounds that failed in samples whose other compounds stand.
    let mut lost: Vec<(String, Vec<String>)> = vec![];
    for r in &judged {
        for c in texts(&r["verdict"], "not_usable") {
            add(&mut lost, c, r["run"].to_string());
        }
        for t in texts(&r["verdict"], "reasons") {
            add(&mut why, &format!("{}: {t}", word(&r["verdict"]["state"])), r["run"].to_string());
        }
    }
    let rest = why.len().saturating_sub(REMARKS);
    let mut said: Vec<Value> = why.into_iter().take(REMARKS).map(|(t, at)| json!({ "text": t, "runs": ranges(&at) })).collect();
    if rest > 0 { said.push(json!({ "text": format!("{rest} more reasons. Ask for detail run") })) }
    json!({ "nothing_against": count("usable"), "look": count("look"), "partly_usable": count("partly usable"), "not_usable": count("not usable"), "compounds_not_usable": lost.into_iter().map(|(c, at)| json!({ "compound": c, "runs": ranges(&at) })).collect::<Vec<_>>(), "reasons": said })
}

/// Peaks outside every window of the method: the same one in several runs is one row. No check
/// looks at them, so an impurity would otherwise pass in silence.
fn other_peaks(v: &Value) -> Value {
    const MOST: usize = 12;
    struct One { at: f64, wide: f64, percent: f64, top: u64, runs: Vec<u64>, blank: bool }
    let mut all: Vec<One> = vec![];
    for r in list(v, "runs") {
        let (n, blank) = (r["run"].as_u64().unwrap_or(0), r["role"] == "blank");
        let named: Vec<u64> = list(r, "amounts").filter_map(|a| a["peak"].as_u64()).collect();
        for (_, p) in list(r, "peaks").enumerate().filter(|(k, _)| !named.contains(&(*k as u64))) {
            let g = |k: &str| p[k].as_f64().unwrap_or(0.0);
            let (at, wide, percent) = (g("retention_min"), g("width_half_min"), if blank { 0.0 } else { g("area_percent") });
            let apart = |o: &One| (o.at - at).abs();
            let same = all.iter_mut().filter(|o| apart(o) <= o.wide.max(wide) && !o.runs.contains(&n)).min_by(|a, b| apart(a).total_cmp(&apart(b)));
            let one = match same { Some(o) => o, None => { all.push(One { at, wide, percent, top: n, runs: vec![], blank: false }); all.last_mut().unwrap() } };
            if percent > one.percent { (one.at, one.wide, one.percent, one.top) = (at, wide, percent, n) }
            if blank { one.blank = true } else { one.runs.push(n) }
        }
    }
    all.retain(|o| !o.runs.is_empty());
    all.sort_by(|a, b| b.percent.total_cmp(&a.percent));
    let rest = (all.len() > MOST).then(|| format!("{} more, none above {}% of the area of its run", all.len() - MOST, sig(&json!(all[MOST].percent))));
    all.truncate(MOST);
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    if all.is_empty() { return Value::Null }
    let tested = list(v, "runs").any(|r| !r["related"].is_null());
    json!({ "about": if tested { "Outside every window of the method. detail run shows them against the limits for impurities" } else { "Outside every window of the method. No check looks at them" },
        "columns": ["at_min", "runs", "largest_area_percent", "in_run", "also_in_blank"], "not_listed": rest,
        "rows": all.iter().map(|o| json!([sig(&json!((o.at * 1e3).round() / 1e3)), ranges(&o.runs.iter().map(u64::to_string).collect::<Vec<_>>()), (o.percent * 100.0).round() / 100.0, o.top, o.blank])).collect::<Vec<_>>() })
}

/// The peak a check names only by its time, counted from 1, with its retention.
pub fn peak_of_check(v: &Value, f: &Value) -> Option<(u64, f64)> {
    let n = f["run"].as_u64()? as usize;
    let r = v["runs"].get(n.checked_sub(1)?)?;
    let at: f64 = f["compound"].as_str()?.strip_prefix("Peak at ")?.split_whitespace().next()?.parse().ok()?;
    let peaks = r["related"]["peaks"].as_array()?;
    let (k, p) = peaks.iter().enumerate().min_by(|a, b| {
        let da = (a.1["retention_min"].as_f64().unwrap_or(f64::MAX) - at).abs();
        let db = (b.1["retention_min"].as_f64().unwrap_or(f64::MAX) - at).abs();
        da.total_cmp(&db)
    })?;
    let retention = p["retention_min"].as_f64()?;
    ((retention - at).abs() <= 0.005).then_some((k as u64 + 1, retention))
}

/// Whether the compound a check names is a real compound of the method, not a peak label.
pub fn compound_of_check(v: &Value, f: &Value) -> bool {
    let Some(n) = f["run"].as_u64().and_then(|n| n.checked_sub(1)) else { return false };
    let Some(r) = v["runs"].get(n as usize) else { return false };
    let name = f["compound"].as_str().unwrap_or("");
    !name.is_empty() && (list(r, "amounts").any(|a| a["compound"] == name) || list(v, "curves").any(|c| c["compound"] == name))
}

/// A sequence in few words.
pub fn sequence(v: &Value, unit: &str) -> Value {
    let names: Vec<&str> = list(v, "curves").map(|c| word(&c["compound"])).collect();
    let base = if unit.is_empty() { "amount".into() } else { format!("amount in {unit}") };
    let failed = v["failed_checks"].as_array().cloned().unwrap_or_else(|| failed_checks(v));
    let curves: Vec<Value> = list(v, "curves").map(|c| {
        let f = &c["fit"];
        let mut o = json!({ "compound": c["compound"], "problem": c["problem"], "notes": c["notes"], "detection_note": c["detection_note"] });
        if c["internal"] == true {
            o["problem"] = Value::Null;
            o["is"] = json!("internal standard");
        } else if !f.is_null() {
            for (i, k) in ["c0", "c1", "c2"].iter().enumerate().filter(|(i, _)| *i < 2 || f["coefficients"][2] != 0.0) {
                o[*k] = sig(&f["coefficients"][i]);
            }
            for k in ["r2", "low", "high", "lod", "loq"] {
                o[k] = sig(&f[k]);
            }
            let out: Vec<&Value> = list(c, "points").filter(|p| p["skipped"] == true || p["zero"] == true).map(|p| &p["run"]).collect();
            o["runs_left_out"] = json!(out);
        }
        lean(&mut o);
        o
    }).collect();
    let all = v["runs"].as_array().map_or(0, Vec::len);
    let bare = names.is_empty();
    let mut columns = vec!["run", "sample", "role"];
    if bare { columns.push("peaks") } else { columns.extend(&names) }
    // Many compounds make long rows, so there are fewer of them.
    let most = ROWS.min(CELLS / columns.len()).max(20);
    let rows: Vec<Value> = list(v, "runs").take(most).map(|r| {
        let mut row = vec![r["run"].clone(), r["sample"].clone(), r["role"].clone()];
        if bare { row.push(json!(r["peaks"].as_array().map_or(0, Vec::len))) } else { row.extend(list(r, "amounts").map(amount_of)) }
        json!(row)
    }).collect();
    let more = "Ask for detail run";
    let shown = failed.len().min(100);
    let mut next = vec![];
    // A standard far from its own curve may be labelled wrongly, and only that tool looks for it.
    if let Some(f) = failed.iter().find(|f| f["run"].is_number() && f["check"] == "Error %" && compound_of_check(v, f)) {
        next.push(format!("explain_result with run {} and compound {} to see why, and whether a standard seems to be labelled wrongly", f["run"], word(&f["compound"])));
    }
    let target = failed.iter().filter(|f| f["run"].is_number() && f["compound"].is_string()).find(|f| peak_of_check(v, f).is_some() || compound_of_check(v, f));
    if let Some(f) = target {
        if let Some((peak, at)) = peak_of_check(v, f) {
            let at = (at * 1000.0).round() / 1000.0;
            next.push(format!("look with run {} and peak {} to see the peak at {} {}", f["run"], peak, sig(&json!(at)), along(v)));
        } else {
            next.push(format!("look with run {} and compound {} to see the peak", f["run"], word(&f["compound"])));
        }
    }
    next.push("detail run with a run number for every peak of that run".into());
    let mut o = json!({
        "amount_unit": v["amount_unit"], "measured_in": v["measured_in"].as_str().unwrap_or("min"), "area_unit": area_unit(v), "verdict": verdict(v), "passed": v["passed"], "failed": v["failed"], "failed_checks": failed[..shown],
        "failed_checks_not_listed": (failed.len() > shown).then(|| format!("{} more. export_table with what checks writes them all", failed.len() - shown)),
        "samples": samples(v), "problems": v["problems"], "edits": v["edits"], "drift": v["drift"], "uniformity": v["uniformity"],
        "curve": if bare { Value::Null } else { json!("response = c0 + c1 * amount + c2 * amount^2") }, "curves": curves,
        "amounts": if bare { Value::Null } else { json!(base) }, "columns": columns, "rows": rows,
        "rows_not_listed": (all > most).then(|| format!("runs {} to {all}. export_table writes them all", most + 1)),
        "other_peaks": if bare { Value::Null } else { other_peaks(v) }, "remarks": remarks(grouped(v), more), "not_tested": not_tested(v),
        "repeats": { "columns": ["compound", "runs", "mean", "of", "rsd_percent", "pass"], "rows": list(v, "repeats").take(ROWS).map(|g| json!([g["compound"], list(g, "runs").map(Value::to_string).collect::<Vec<_>>().join(" "), sig(&g["mean"]), g["of"], sig(&g["rsd_percent"]), match g["pass"].as_bool() { Some(true) => "passed", Some(false) => "failed", None => "no limit set" }])).collect::<Vec<_>>() },
        "next": next,
    });
    // Without a limit the last column says the same everywhere.
    if v["repeats"].as_array().is_some_and(|l| l.iter().all(|g| g["pass"].is_null())) {
        o["repeats"]["columns"].as_array_mut().map(Vec::pop);
        o["repeats"]["rows"].as_array_mut().into_iter().flatten().for_each(|r| { r.as_array_mut().map(Vec::pop); });
    }
    round_edits(&mut o);
    if bare { o["note"] = json!("The method names no compounds, so there are no amounts. Add method.compounds") }
    lean(&mut o);
    // These two always stand there, or their absence could be mistaken for an oversight.
    (o["passed"], o["failed"]) = (v["passed"].clone(), v["failed"].clone());
    o
}

pub fn round_edits(o: &mut Value) {
    for e in o["edits"].as_array_mut().into_iter().flatten() {
        for k in ["area_before", "area_after"] {
            if e[k].is_number() { e[k] = sig(&e[k]) }
        }
    }
}

const PEAK: [(&str, &str); 11] = [("retention_min", "retention_min"), ("height", "height"), ("area", "area"), ("area_percent", "area_percent"), ("width", "width_half_min"), ("resolution", "resolution"), ("tailing", "tailing"), ("plates", "plates"), ("s/n", "signal_to_noise"), ("kind", "kind"), ("k", "retention_factor")];

/// The peaks of one run as a table, with the remarks on them below. What could not be measured is
/// an empty cell.
pub fn peaks(r: &Value) -> Value {
    let all = r["peaks"].as_array().map_or(0, Vec::len);
    let used: Vec<&(&str, &str)> = PEAK.iter().filter(|(_, k)| *k != "retention_factor" || list(r, "peaks").any(|p| p[*k].is_number())).collect();
    let names: Vec<(u64, &Value)> = list(r, "amounts").filter_map(|a| Some((a["peak"].as_u64()?, a))).collect();
    let mut columns = vec!["peak"];
    if !names.is_empty() { columns.extend(["compound", "amount"]) }
    let few = |k: &str, v: &Value| match (k, v.as_f64()) {
        ("resolution" | "tailing" | "area_percent" | "retention_factor", Some(f)) if f.abs() >= 0.1 => json!((f * 100.0).round() / 100.0),
        ("plates" | "signal_to_noise", Some(f)) if f.abs() >= 10.0 => json!(f.round() as i64),
        _ => sig(v),
    };
    // A column with nothing in it is named once and not written out for every peak.
    let (used, empty): (Vec<&(&str, &str)>, Vec<&(&str, &str)>) = used.into_iter().partition(|(_, k)| all < 5 || list(r, "peaks").any(|p| !p[*k].is_null()));
    columns.extend(used.iter().map(|(n, _)| *n));
    let rows: Vec<Value> = list(r, "peaks").enumerate().take(ROWS).map(|(k, p)| {
        let mut row = vec![json!(k + 1)];
        if !names.is_empty() {
            let a = names.iter().find(|(i, _)| *i == k as u64).map(|x| x.1);
            row.extend([a.map_or(Value::Null, |a| a["compound"].clone()), a.map_or(Value::Null, amount_of)]);
        }
        row.extend(used.iter().map(|(_, k)| few(k, &p[*k])));
        json!(row)
    }).collect();
    let mut said = vec![];
    for (k, p) in list(r, "peaks").enumerate() {
        let a = names.iter().find(|(i, _)| *i == k as u64).map(|x| x.1);
        let at = format!("{}", k + 1);
        // The flags of an amount begin with the warnings of its peak.
        match a { Some(a) => texts(a, "flags").chain(a["note"].as_str()).for_each(|t| add(&mut said, t, at.clone())), None => texts(p, "warnings").for_each(|t| add(&mut said, t, at.clone())) }
        if p["manual"] == true { add(&mut said, "set by hand", at.clone()) }
        if p["retention_factor"].as_f64().is_some_and(|k| k < 0.0) { add(&mut said, "The void time lies after this peak, so its retention factor means nothing", at) }
    }
    let missing: Vec<&Value> = list(r, "amounts").filter(|a| a["peak"].is_null()).map(|a| &a["compound"]).collect();
    let mut o = json!({
        "columns": columns, "rows": rows, "rows_not_listed": (all > ROWS).then(|| format!("peaks {} to {all}. Ask for detail full with save_as", ROWS + 1)),
        "not_measured": empty.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        "remarks": remarks(said.into_iter().map(|(t, at)| (t, vec![ranges(&at)])).collect(), "Ask for detail full with save_as"), "not_found": missing,
    });
    for e in o["remarks"].as_array_mut().into_iter().flatten() {
        if let Some(at) = e.as_object_mut().and_then(|o| o.remove("at")) { e["peaks"] = at }
    }
    o
}

/// The top of an answer about one run.
fn head(r: &Value) -> Value {
    json!({ "run": r["run"], "file": r["file"], "sample": r["sample"], "role": r["role"], "signal": r["signal"], "units": r["units"], "measured_in": along(r), "area_unit": r["area_unit"], "marks": r["marks"], "noise": sig(&r["noise"]), "peak_width_min": sig(&r["peak_width_min"]), "widening": sig(&r["widening"]), "notes": texts(r, "file_notes").chain(texts(r, "notes")).collect::<Vec<_>>(), "edits": r["edits"] })
}

fn joined(mut a: Value, b: Value) -> Value {
    if let (Some(a), Value::Object(b)) = (a.as_object_mut(), b) { a.extend(b) }
    round_edits(&mut a);
    lean(&mut a);
    a
}

/// find_peaks in few words.
pub fn one_file(r: &Value) -> Value {
    let mut o = joined(head(r), peaks(r));
    // One run by itself has no part to play.
    o.as_object_mut().map(|o| o.remove("role"));
    if r["peaks"].as_array().is_none_or(Vec::is_empty) { o["peaks"] = json!("none stands clear of the noise") }
    o
}

/// Everything about one run of a sequence but the points themselves.
pub fn run(v: &Value, n: usize) -> Result<Value, String> {
    let all = v["runs"].as_array().map_or(0, Vec::len);
    let r = v["runs"].get(n.wrapping_sub(1)).ok_or_else(|| format!("there is no run {n}. The sequence has {all}"))?;
    let mut o = joined(head(r), peaks(r));
    o["amount_unit"] = v["amount_unit"].clone();
    o["edits"] = json!(list(v, "edits").filter(|e| e["run"] == n).collect::<Vec<_>>());
    round_edits(&mut o);
    o["problems"] = json!(list(v, "problems").filter(|e| e["run"] == n).collect::<Vec<_>>());
    o["errors"] = json!({ "columns": ["compound", "error_percent"], "rows": list(r, "amounts").filter(|a| a["error_percent"].is_number()).map(|a| json!([a["compound"], sig(&a["error_percent"])])).collect::<Vec<_>>() });
    for k in ["verdict", "prepared", "related"] {
        o[k] = r[k].clone();
    }
    // Counted from 1, like the peaks above.
    o["related"].get_mut("peaks").and_then(Value::as_array_mut).into_iter().flatten().for_each(|p| if let Some(k) = p["peak"].as_u64() { p["peak"] = json!(k + 1) });
    let content: Vec<Value> = list(r, "amounts").filter(|a| a["prepared"].is_object()).map(|a| { let mut p = a["prepared"].clone(); p["compound"] = a["compound"].clone(); p }).collect();
    o["content"] = json!(content);
    o["checks"] = json!({ "columns": ["compound", "check", "value", "limit", "pass"], "rows": list(r, "checks").map(|c| json!([c["compound"], c["check"], if c["value"].is_null() { json!("could not be measured") } else { sig(&c["value"]) }, format!("{} {}", if c["at_least"] == true { "at least" } else { "at most" }, sig(&c["limit"])), c["pass"]])).collect::<Vec<_>>() });
    lean(&mut o);
    Ok(o)
}

/// A comparison with the instrument software as tables.
pub fn instrument(v: &Value) -> Value {
    const COLUMNS: [&str; 7] = ["retention_min", "area_share_percent", "their_area", "our_area", "area_difference_percent", "on_their_baseline_percent", "height_difference_percent"];
    let signals: Vec<Value> = list(v, "signals").map(|s| {
        let mut said = vec![];
        for r in list(s, "rows") {
            let at = format!("{:.3} {}", r["retention_min"].as_f64().unwrap_or(0.0), along(v));
            if r["our_area"].is_null() { add(&mut said, "We found no such peak", at.clone()) }
            texts(r, "warnings").for_each(|t| add(&mut said, t, at.clone()));
        }
        let mut o = json!({ "signal": s["signal"], "their_peaks": s["their_peaks"], "our_peaks": s["our_peaks"], "columns": COLUMNS, "rows": list(s, "rows").map(|r| json!(COLUMNS.iter().map(|k| match r[*k].as_f64() { Some(f) if k.ends_with("percent") => json!((f * 1000.0).round() / 1000.0 + 0.0), _ => sig(&r[*k]) }).collect::<Vec<_>>())).collect::<Vec<_>>(), "remarks": remarks(said, "isocratic compare lists them") });
        lean(&mut o);
        o
    }).collect();
    {
        let mut o = json!({ "file": v["file"], "measured_in": v["measured_in"], "signals": signals });
        lean(&mut o);
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracket_runs_are_numbered_like_every_other_run() {
        let mut v = json!({
            "runs": [{ "id": 11 }, { "id": 22 }, { "id": 33 }],
            "curves": [{ "compound": "A", "brackets": [{ "before": [11, 22], "after": [33], "runs": [33] }] }]
        });
        number_runs(&mut v, &[11, 22, 33]);
        let b = &v["curves"][0]["brackets"][0];
        assert_eq!((&b["before"], &b["after"], &b["runs"]), (&json!([1, 2]), &json!([3]), &json!([3])));
    }
}
