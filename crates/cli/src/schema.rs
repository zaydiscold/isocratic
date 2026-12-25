//! What each tool takes, as JSON Schema, and the one checker that holds every call to it. The
//! schema an agent reads is the schema that is enforced, so the two cannot drift apart.
use serde_json::{json, Value};

// Pieces of schemas -----------------------------------------------------

pub fn text(about: &str) -> Value {
    json!({ "type": "string", "description": about })
}
pub fn number(about: &str) -> Value {
    json!({ "type": "number", "description": about })
}
pub fn above_zero(about: &str) -> Value {
    json!({ "type": "number", "exclusiveMinimum": 0, "description": about })
}
pub fn one_of(words: &[&str], about: &str) -> Value {
    json!({ "type": "string", "enum": words, "description": about })
}
pub fn yes(about: &str) -> Value {
    json!({ "type": "boolean", "description": about })
}
/// An object that takes these fields and no others.
pub fn object(fields: Value, need: &[&str]) -> Value {
    json!({ "type": "object", "properties": fields, "required": need, "additionalProperties": false })
}
pub fn file() -> Value {
    text("Path to one run, any kind that read_run opens")
}
pub fn signal() -> Value {
    json!({ "type": ["integer", "string"], "minimum": 0, "description": "Detector signal, by number from 0 or by name. Default 0" })
}
pub fn injection() -> Value {
    json!({ "type": ["integer", "string"], "minimum": 1, "description": "Which run of a file that holds several, by number from 1 or by name" })
}
pub fn time_unit() -> Value {
    one_of(&["minutes", "seconds"], "Only for text that does not say")
}
pub fn run() -> Value {
    json!({ "type": "integer", "minimum": 1, "description": "Which run, counted from 1" })
}
pub fn to_file(about: &str) -> Value {
    text(&format!("New file {about}"))
}
pub fn project_file() -> Value {
    text("Path to an .isocratic or .json project, or demo")
}
pub fn allow_outside() -> Value {
    yes("Let project_file name files outside its folder, also through a link. Only if you trust it")
}

/// A change made by hand, as the engine takes it.
pub fn edit() -> Value {
    let kind = |k: &str| json!({ "const": k });
    json!({ "type": "object", "description": "set: one peak between two times on a straight baseline. split: cut a peak at a time. remove: drop peaks whose top lies between two times", "oneOf": [
        object(json!({ "kind": kind("set"), "start_min": { "type": "number" }, "end_min": { "type": "number" } }), &["kind", "start_min", "end_min"]),
        object(json!({ "kind": kind("split"), "at_min": { "type": "number" } }), &["kind", "at_min"]),
        object(json!({ "kind": kind("remove"), "start_min": { "type": "number" }, "end_min": { "type": "number" } }), &["kind", "start_min", "end_min"]),
    ] })
}

fn integration() -> Value {
    let mut o = object(json!({
        "peak_width_min": above_zero("Width at half height of the narrowest peak"),
        "widening": { "type": "number", "minimum": 0, "exclusiveMaximum": 1, "description": "How much wider peaks get per minute" },
        "slope": above_zero("Slope that starts a peak, per minute"), "min_height": { "type": "number", "minimum": 0 },
        "from_min": { "type": "number" }, "to_min": { "type": "number" }, "overlap": { "type": "string", "enum": ["auto", "drop", "fit"], "description": "Merged peaks: auto, cut at the valley, or fit curves" },
        "dips": yes("Count what goes below the baseline as peaks"),
    }), &[]);
    o["description"] = json!("Leave out unless a result looks wrong: it is measured from the standards");
    o
}

pub fn method() -> Value {
    let limit = json!({ "type": "number" });
    object(json!({
        "compounds": { "type": "array", "items": object(json!({ "name": { "type": "string", "minLength": 1 }, "retention_min": { "type": "number" }, "window_min": above_zero("Half width of the time window. Default 0.15"), "relative_response": above_zero("For impurities. Default 1"), "limit_percent": { "type": "number", "minimum": 0 } }), &["name", "retention_min"]) },
        "calibration": object(json!({
            "curve": { "type": "string", "enum": ["linear", "linear_zero", "quadratic", "one_point"] }, "weight": { "type": "string", "enum": ["none", "1/x", "1/x2"], "description": "Default 1/x" },
            "height": yes("Heights in place of areas"), "unit": { "type": "string" }, "internal": text("Name of the compound that is the internal standard. State its amount in every run or in none"),
            "bracketing": one_of(&["none", "overall", "each"], "each takes out drift between the standards before and after a sample"),
        }), &[]),
        "integration": integration(),
        "fixed_windows": yes("Keep time windows in place in a run that came early or late"),
        "void_min": { "type": "number", "minimum": 0, "description": "Void time, for retention factors" },
        "limits": object(json!({ "min_resolution": limit, "min_tailing": limit, "max_tailing": limit, "min_plates": limit, "min_signal_to_noise": limit, "min_r2": limit, "max_error_percent": limit, "max_rsd_percent": limit, "max_drift_percent": limit, "internal_range_percent": { "type": "array", "minItems": 2, "maxItems": 2, "items": limit }, "max_blank_percent": limit }), &[]),
        "related": object(json!({
            "main": text("Compound the impurities are measured against"), "against": one_of(&["total", "main", "reference"], "Whole area, the main peak, or a diluted reference"),
            "reference": object(json!({ "sample": { "type": "string" }, "percent": above_zero("What it stands for") }), &["sample", "percent"]), "threshold_percent": { "type": "number", "minimum": 0 }, "decimals": { "type": "integer", "minimum": 0, "maximum": 6, "description": "Places below 1%. Not given: as many as the threshold and limits have, at least 2" }, "round_first": { "type": "boolean" },
            "ignore_before_min": { "type": "number" }, "limit_percent": { "type": "number", "minimum": 0 }, "limit_total_percent": { "type": "number", "minimum": 0 },
        }), &["main"]),
        "uniformity": object(json!({ "compound": { "type": "string" }, "target_percent": above_zero("Default 100") }), &["compound"]),
    }), &[])
}

pub fn project() -> Value {
    let mut p = object(json!({
        "method": method(),
        "runs": { "type": "array", "minItems": 1, "items": object(json!({
            "file": { "type": "string", "minLength": 1 }, "sample": text("In place of the name in the file"), "role": one_of(&["standard", "check", "unknown", "sample", "blank"], "Default unknown"),
            "amount": { "type": "number", "minimum": 0, "description": "What a standard or check holds of every compound" },
            "amounts": { "type": "object", "additionalProperties": { "type": "number", "minimum": 0 }, "description": "The same per compound, by name" },
            "dilution": above_zero("Times the sample was diluted"), "signal": { "type": ["integer", "string"], "minimum": 0 }, "time_unit": { "type": "string", "enum": ["minutes", "seconds"] }, "injection": injection(),
            "prep": object(json!({ "weight": above_zero("Weighed amount"), "purity_percent": above_zero("Default 100"), "volumes": { "type": "array", "description": "Flask, then [taken, made up to] for each dilution" }, "unit_weight": above_zero("Average weight of a tablet"), "label_claim": above_zero("Stated content"), "label_claims": { "type": "object", "additionalProperties": { "type": "number", "minimum": 0 } }, "recovery_percent": above_zero("Default 100") }), &[]),
            "edits": { "type": "array", "items": edit() }, "skip": { "type": "array", "items": { "type": "string" }, "description": "Compounds to leave out of the curve" },
            "reference": { "type": "boolean", "description": "One of the runs that show what is usual when many runs are put side by side in the app" },
            "bands": { "type": "array", "maxItems": 20, "description": "Traces to add out of the spectra of the run, by wavelength. signal then names one", "items": object(json!({ "nm": above_zero("Wavelength"), "width": { "type": "number", "minimum": 0, "description": "Default 4 nm" } }), &["nm"]) },
        }), &["file"]) },
    }), &[]);
    p["description"] = json!("A sequence. Leave runs out to take every run in folder, with roles and amounts guessed from the names. For runs measured in ml, every value that ends in _min is in ml");
    p
}

/// The same project for tools that are used after process_sequence. It is checked just as strictly.
/// Written out in full in every tool, it would cost an agent thousands of tokens before it begins.
pub fn same_project() -> Value {
    json!({ "type": "object", "description": "As in process_sequence", "properties": { "method": { "type": "object" }, "runs": { "type": "array", "items": { "type": "object" } } } })
}

/// Things to try or to suggest. Each does one thing.
pub fn changes() -> Value {
    json!({ "type": "array", "minItems": 1, "maxItems": 50, "description": "Each does one thing: {run, edit}, {run, clear_edit}, {run, leave_out}, {run, bring_back}, {compound, retention_min and/or window_min} or {setting, value}", "items": object(json!({
        "run": run(), "edit": edit(), "clear_edit": { "type": "integer", "minimum": 1, "description": "Takes back this hand edit of the run, counted from 1" },
        "leave_out": text("Compound to leave out of its curve for this standard"), "bring_back": text("Compound to put back on its curve"),
        "compound": text("Compound to look for elsewhere"), "retention_min": { "type": "number" }, "window_min": above_zero("Half width"),
        "setting": one_of(&SETTINGS, "What to set"), "value": { "type": ["number", "string", "boolean", "null"], "description": "null makes it automatic" },
    }), &[]) })
}
/// The same list for tools that are used after try_changes, held to the same rules.
pub fn same_changes() -> Value {
    json!({ "type": "array", "minItems": 1, "maxItems": 50, "items": { "type": "object" }, "description": "Changes to make first, as in try_changes" })
}
pub const SETTINGS: [&str; 12] = ["peak_width_min", "widening", "slope", "min_height", "from_min", "to_min", "overlap", "dips", "fixed_windows", "curve", "weight", "height"];

// Checking --------------------------------------------------------------

/// How many letters to change to get from one word to the other.
pub fn apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().take(80).collect(), b.to_lowercase().chars().take(80).collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut corner = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let next = (corner + (a[i - 1] != b[j - 1]) as usize).min(row[j] + 1).min(row[j - 1] + 1);
            corner = std::mem::replace(&mut row[j], next);
        }
    }
    row[b.len()]
}

/// " Did you mean ...?" when one of the known words is close.
pub fn meant<'a>(word: &str, known: impl Iterator<Item = &'a str>) -> String {
    let near = known.map(|k| (apart(word, k), k)).min().filter(|(d, k)| *d <= 1 + k.chars().count() / 5 && *d < word.chars().count().min(k.chars().count()));
    near.map_or(String::new(), |(_, k)| format!(" Did you mean \"{k}\"?"))
}

fn shown(v: &Value) -> String {
    let long = |s: String| if s.chars().count() > 60 { format!("{}…", s.chars().take(60).collect::<String>()) } else { s };
    match v {
        Value::String(s) => format!("the text \"{}\"", long(crate::session::tidy(s))),
        Value::Array(_) => "a list".into(),
        Value::Object(_) => "an object".into(),
        other => other.to_string(),
    }
}

fn is(v: &Value, kind: &str) -> bool {
    match kind {
        "string" => v.is_string(),
        "number" => v.is_number(),
        "integer" => v.as_f64().is_some_and(|f| f.fract() == 0.0 && f.abs() < 1e15),
        "boolean" => v.is_boolean(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        "null" => v.is_null(),
        _ => false,
    }
}

fn spoken(kind: &str) -> &str {
    match kind { "string" => "text", "number" => "a number", "integer" => "a whole number", "boolean" => "true or false", "array" => "a list", "object" => "an object", other => other }
}

/// Holds a value to a schema. The answer to a slip names the place and says what is allowed there.
/// A field that is null counts as left out.
pub fn check(v: &Value, schema: &Value, at: &str) -> Result<(), String> {
    walk(v, schema, at, false)
}
/// The same for a whole call. Its own fields are then named without the tool in front.
pub fn check_call(v: &Value, schema: &Value, tool: &str) -> Result<(), String> {
    walk(v, schema, tool, true)
}

fn walk(v: &Value, schema: &Value, at: &str, top: bool) -> Result<(), String> {
    let words = |k: &str| -> Vec<&str> { schema[k].as_array().into_iter().flatten().filter_map(Value::as_str).collect() };
    let kinds = schema["type"].as_str().map_or_else(|| words("type"), |t| vec![t]);
    if !kinds.is_empty() && !kinds.iter().any(|k| is(v, k)) {
        let want: Vec<&str> = kinds.iter().map(|k| spoken(k)).collect();
        return Err(format!("{at} must be {}, not {}", want.join(" or "), shown(v)));
    }
    if let Some(list) = schema["enum"].as_array().filter(|l| !l.contains(v)) {
        let list: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
        return Err(format!("{at} can be {}, not {}", list.join(", "), shown(v)));
    }
    if let Some(n) = v.as_f64() {
        for (key, fine, how) in [("minimum", &(|l| n >= l) as &dyn Fn(f64) -> bool, "at least"), ("exclusiveMinimum", &|l| n > l, "above"), ("maximum", &|l| n <= l, "at most"), ("exclusiveMaximum", &|l| n < l, "below")] {
            if let Some(l) = schema[key].as_f64().filter(|l| !fine(*l)) {
                return Err(format!("{at} must be {how} {l}, not {n}"));
            }
        }
    }
    if let Some(s) = v.as_str() {
        if s.chars().count() < schema["minLength"].as_u64().unwrap_or(0) as usize {
            return Err(format!("{at} is empty"));
        }
        if let Some(l) = schema["maxLength"].as_u64().filter(|l| s.chars().count() > *l as usize) {
            return Err(format!("{at} is longer than {l} characters"));
        }
    }
    if let Some(list) = v.as_array() {
        if list.len() < schema["minItems"].as_u64().unwrap_or(0) as usize {
            return Err(format!("{at} is an empty list"));
        }
        if let Some(l) = schema["maxItems"].as_u64().filter(|l| list.len() > *l as usize) {
            return Err(format!("{at} holds {} entries. The most is {l}", list.len()));
        }
        if schema["items"].is_object() {
            for (i, x) in list.iter().enumerate() {
                check(x, &schema["items"], &format!("{at}[{i}]"))?;
            }
        }
    }
    let Some(o) = v.as_object() else { return Ok(()) };
    if let Some(forms) = schema["oneOf"].as_array() {
        // Every choice here is told apart by its kind.
        let kinds: Vec<&str> = forms.iter().filter_map(|f| f["properties"]["kind"]["const"].as_str()).collect();
        return match forms.iter().find(|f| f["properties"]["kind"]["const"] == v["kind"]) {
            Some(f) => check(v, f, at),
            None if v["kind"].is_null() => Err(format!("{at} needs \"kind\". It can be {}", kinds.join(", "))),
            None => Err(format!("{at}.kind can be {}, not {}", kinds.join(", "), shown(&v["kind"]))),
        };
    }
    let inside = |k: &str| if top { k.to_string() } else { format!("{at}.{k}") };
    let (fields, more) = (schema["properties"].as_object(), &schema["additionalProperties"]);
    for (k, x) in o {
        match fields.and_then(|f| f.get(k)) {
            Some(_) if x.is_null() => {}
            Some(s) => check(x, s, &inside(k))?,
            None if more.is_object() => check(x, more, &inside(k))?,
            None if *more == false => {
                let known = || fields.into_iter().flatten().map(|(k, _)| k.as_str());
                return Err(format!("{at} has no option \"{}\".{} It takes: {}", crate::session::tidy(k), meant(k, known()), known().collect::<Vec<_>>().join(", ")));
            }
            None => {}
        }
    }
    match words("required").into_iter().find(|k| v[*k].is_null()) {
        Some(k) => Err(format!("{at} needs \"{k}\"")),
        None => Ok(()),
    }
}

/// What the app and `save` add to each run of a project. An agent never writes these.
const KEPT: [&str; 8] = ["data_from", "path", "sha256", "data", "also", "kept", "vendor", "demo"];

/// Holds a project to its schema and its names to each other. A sealed project was checked when it
/// was made, and may remember compounds that were taken out since.
pub fn check_project(p: &Value, at: &str) -> Result<(), String> {
    let Some(o) = p.as_object() else { return Err(format!("{at} must be an object with method and runs, not {}", shown(p))) };
    if p["runs"].is_null() { return Err(format!("{at} needs \"runs\", the list of its files")) }
    if p["trail"].as_array().is_some_and(|t| !t.is_empty()) {
        return Ok(());
    }
    // Stored files are long, so they are looked past rather than copied.
    let light = |v: &Value, past: &[&str]| -> Value { v.as_object().map_or_else(|| v.clone(), |o| o.iter().filter(|(k, _)| !past.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect()) };
    let mut slim: Value = o.iter().filter(|(k, _)| !["runs", "format", "version", "name", "trail"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>().into();
    slim["runs"] = p["runs"].as_array().map_or_else(|| p["runs"].clone(), |r| r.iter().map(|r| light(r, &KEPT)).collect());
    check(&slim, &project(), at)?;
    let names: Vec<&str> = p["method"]["compounds"].as_array().into_iter().flatten().filter_map(|c| c["name"].as_str()).collect();
    let known = |name: &str, place: String| if names.contains(&name) { Ok(()) } else { Err(format!("{place} names \"{}\", which is not in method.compounds.{} It has: {}", crate::session::tidy(name), meant(name, names.iter().copied()), if names.is_empty() { "nothing yet".into() } else { names.join(", ") })) };
    for (i, r) in p["runs"].as_array().into_iter().flatten().enumerate() {
        r["amounts"].as_object().into_iter().flatten().try_for_each(|(k, _)| known(k, format!("{at}.runs[{i}].amounts")))?;
        r["skip"].as_array().into_iter().flatten().filter_map(Value::as_str).try_for_each(|k| known(k, format!("{at}.runs[{i}].skip")))?;
    }
    p["method"]["calibration"]["internal"].as_str().map_or(Ok(()), |k| known(k, format!("{at}.method.calibration.internal")))
}
