//! What the terminal commands and the agent tools have in common.
use isocratic_core::{engine::Engine, io::masslynx};
pub use isocratic_core::export::base64 as to_base64;
use crate::{brief, changes, schema};
use serde_json::{json, Value};
use std::{collections::HashMap, fmt::Write, fs, io::{ErrorKind, Read as _, Write as _}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Default)]
pub struct Session {
    pub engine: Engine,
    /// "minutes" or "seconds", for text files that do not say.
    pub time_unit: Value,
    /// The program that asks, by its own account. Nothing at the command line.
    pub agent: Option<Agent>,
    /// The detector signals of every run a project opened, by the engine's number for the run.
    pub signals: HashMap<u32, Value>,
    /// The fingerprints of every file of a run, as it was read for the sums.
    pub prints: HashMap<u32, Vec<Value>>,
    /// Which injection, by number or name, in a file or folder that holds a whole sequence.
    pub injection: Value,
    /// Told how many files of how many are done. It says whether to go on.
    pub watch: Option<Watch>,
    /// What was read from the names of files where a call left it open, to pass on with the answer.
    pub guessed: Value,
    /// The folder that names from inside a project file must stay in, with every link followed.
    /// Without one nothing holds them back: then the caller wrote the names, or vouched for them.
    pub fence: Option<PathBuf>,
}
pub type Watch = Box<dyn FnMut(usize, usize) -> bool>;

/// Endings of files and folders that hold runs. A folder that is a run or holds them stands here too.
pub const RUNS: [&str; 15] = ["cdf", "ch", "uv", "dx", "lcd", "gcd", "cmbx", "prm", "mzml", "csv", "tsv", "txt", "asc", "arw", "zip"];
pub const RUN_FOLDERS: [&str; 4] = ["d", "raw", "rslt", "sirslt"];

/// The files that make up one run.
struct Parts {
    /// The first one, then the other wavelengths.
    traces: Vec<PathBuf>,
    /// What the instrument software made of it.
    report: Option<PathBuf>,
    /// Everything else in its folder.
    beside: Vec<String>,
    /// Which injection of the file itself.
    injection: Value,
}

/// A run that is not measured in minutes must not show numbers under a name that says so. Every
/// field and column that ends in "_min" gets the ending of the unit it is in, such as "_ml". Inside
/// the program the names stay the same. This is done once, on the way out. `measured_in` says what
/// holds from there on down.
pub fn in_its_unit(v: &mut Value) {
    in_unit(v, "")
}

fn in_unit(v: &mut Value, ending: &'static str) {
    match v {
        Value::Object(o) => {
            let ending = match o.get("measured_in").and_then(Value::as_str) {
                None => ending,
                Some("min") => "",
                Some("ml") => "_ml",
                Some("CV") => "_cv",
                Some(_) => "_ul",
            };
            let name = |k: &str| k.strip_suffix("_min").filter(|_| !ending.is_empty()).map(|k| format!("{k}{ending}"));
            if let Some(columns) = o.get_mut("columns").and_then(Value::as_array_mut) {
                columns.iter_mut().for_each(|c| if let Some(n) = c.as_str().and_then(name) { *c = json!(n) });
            }
            *o = std::mem::take(o).into_iter().map(|(k, mut v)| {
                in_unit(&mut v, ending);
                (name(&k).unwrap_or(k), v)
            }).collect();
        }
        Value::Array(a) => a.iter_mut().for_each(|x| in_unit(x, ending)),
        _ => {}
    }
}

/// What an area is counted in: signal times seconds, or signal times volume.
fn area_unit(signal: &Value) -> String {
    format!("{} x {}", signal["units"].as_str().filter(|u| !u.is_empty()).unwrap_or("signal"), signal["axis"].as_str().unwrap_or("s"))
}

/// The last step before an answer leaves the program in full. Inside, peaks are numbered by their
/// place in the list, from 0. Outside everything counts from 1, and every run says its units.
pub fn outward(v: &mut Value) {
    let peaks = |r: &Value| r["peaks"].is_array();
    for r in v.get_mut("runs").and_then(Value::as_array_mut).into_iter().flatten().filter(|r| peaks(r)) {
        r.get_mut("related").and_then(|t| t.get_mut("peaks")).and_then(Value::as_array_mut).into_iter().flatten().for_each(|p| if let Some(k) = p["peak"].as_u64() { p["peak"] = json!(k + 1) });
        r["peaks"].as_array_mut().into_iter().flatten().enumerate().for_each(|(k, p)| p["peak"] = json!(k + 1));
        for a in r.get_mut("amounts").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(k) = a["peak"].as_u64() { a["peak"] = json!(k + 1) }
        }
        if r["measured_in"].is_null() { r["measured_in"] = json!("min") }
    }
    if v["runs"].as_array().is_some_and(|r| r.iter().any(peaks)) && v["measured_in"].is_null() { v["measured_in"] = json!("min") }
    in_its_unit(v)
}

/// An agent says who it is. Nobody can check that, so it is written down as a claim.
#[derive(Clone, Debug, Default)]
pub struct Agent {
    pub name: String,
    pub version: String,
}

/// Larger files than this are not chromatograms, and would fill the memory.
const LARGEST: u64 = 500_000_000;

/// The files of a folder that is a run of Waters MassLynx. Nothing for any other folder.
fn masslynx_files(path: &Path) -> Vec<(String, usize)> {
    let all: Vec<(String, usize)> = fs::read_dir(path).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok().filter(|m| m.is_file())?.len() as usize))).collect();
    if masslynx::is_run(all.iter().map(|f| f.0.as_str())) { all } else { vec![] }
}

fn stdin_bytes() -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    std::io::stdin().lock().take(LARGEST + 1).read_to_end(&mut bytes).map_err(|e| format!("standard input: {}", trouble(&e)))?;
    if bytes.is_empty() { return Err("standard input: nothing came in. Pipe one file to the command or give its path".into()) }
    if bytes.len() as u64 > LARGEST { return Err(format!("standard input: more than {} MB", LARGEST / 1_000_000)) }
    Ok(bytes)
}

/// What to say about a name from a project file that leads out of the folder of that file.
pub fn leads_out(name: &str) -> String {
    format!("this project names a file outside its own folder: {}. If you trust it, pass allow_outside: true", tidy(name))
}

/// A file that a project names may be a link, and so may any folder on the way to it. Where it
/// really lies decides. A file that is not there lies nowhere, and opening it says so.
fn kept_in(path: &Path, fence: Option<&Path>) -> Result<(), String> {
    match (fence, fs::canonicalize(path)) {
        (Some(home), Ok(real)) if !real.starts_with(home) => Err(leads_out(&path.to_string_lossy())),
        _ => Ok(()),
    }
}

/// Reads one file, or the files of a folder that is one run. Every one of them is held to the fence.
fn load(path: &Path, fence: Option<&Path>) -> Result<Vec<u8>, String> {
    kept_in(path, fence)?;
    if path.is_dir() {
        let files = masslynx_files(path);
        let functions = files.iter().find(|f| f.0.eq_ignore_ascii_case("_FUNCTNS.INF")).map(|f| load(&path.join(&f.0), fence)).transpose()?.unwrap_or_default();
        let parts = masslynx::wanted(&files, &functions).into_iter().map(|i| Ok((files[i].0.clone(), load(&path.join(&files[i].0), fence)?))).collect::<Result<Vec<_>, String>>()?;
        return masslynx::pack(parts).map_err(|e| format!("{}: {e}", path.display()));
    }
    let sorry = |e: &std::io::Error| format!("{}: {}", path.display(), if e.kind() == ErrorKind::NotFound { missing(path) } else { trouble(e) });
    // Asked before opening: a pipe or a device could keep us waiting for ever.
    let about = fs::metadata(path).map_err(|e| sorry(&e))?;
    if !about.is_file() {
        return Err(format!("{}: this is not a file", path.display()));
    }
    let large = |size: u64| format!("{}: at {} MB this is too large. The most is {} MB", path.display(), size / 1_000_000, LARGEST / 1_000_000);
    if about.len() > LARGEST {
        return Err(large(about.len()));
    }
    // The file may grow while it is read, so the bound holds for the reading too.
    let mut bytes = Vec::with_capacity(about.len() as usize);
    fs::File::open(path).and_then(|f| f.take(LARGEST + 1).read_to_end(&mut bytes)).map_err(|e| sorry(&e))?;
    if bytes.len() as u64 > LARGEST { Err(large(bytes.len() as u64)) } else { Ok(bytes) }
}

/// What the system said, in words that help. Never a bare error number.
pub fn trouble(e: &std::io::Error) -> String {
    match (e.kind(), e.raw_os_error()) {
        (ErrorKind::NotFound, _) => "there is no such file or folder".into(),
        // The Mac keeps programs out of Desktop, Documents and Downloads until a person lets them in.
        (_, Some(1)) if cfg!(target_os = "macos") => "macOS keeps this program out of that folder. Allow it in System Settings, Privacy & Security, Files and Folders, for the program you type commands in".into(),
        (_, Some(32 | 33)) if cfg!(windows) => "another program has this file open. Close it there and try again".into(),
        (ErrorKind::PermissionDenied, _) => "you may not read or write here. Check the permissions of the file and its folder".into(),
        (ErrorKind::StorageFull, _) => "the disk is full".into(),
        _ => { let t = e.to_string(); t.split(" (os error").next().unwrap_or(&t).to_string() }
    }
}

/// Why a file is not there, and what may have been meant.
fn missing(path: &Path) -> String {
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !folder.is_dir() {
        return format!("there is no folder {}", folder.display());
    }
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let wanted = name(path);
    let mut there: Vec<String> = fs::read_dir(folder).into_iter().flatten().flatten().take(5000).map(|e| name(&e.path())).filter(|n| !n.starts_with('.')).collect();
    there.sort();
    // The ending left off is the slip people make most.
    let whole = there.iter().find(|n| Path::new(n).file_stem().is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(&wanted)));
    let near = whole.map_or_else(|| schema::meant(&wanted, there.iter().map(String::as_str)), |n| format!(" Did you mean \"{n}\"?"));
    match path.is_relative().then(std::env::current_dir) {
        Some(Ok(here)) if near.is_empty() => format!("there is no such file. It was looked for in {}", here.display()),
        _ => format!("there is no such file.{near}").trim_end_matches('.').to_string(),
    }
}

/// Text from a file, safe to show: characters that steer a terminal or turn the reading direction
/// around become a visible mark, and line ends become spaces.
pub fn tidy(s: &str) -> String {
    s.chars().map(|c| match c {
        '\n' | '\r' | '\t' => ' ',
        c if steers(c) => '\u{FFFD}',
        c => c,
    }).collect()
}

/// Letters that are as wide as they are high, as in Chinese, Japanese and Korean.
/// Ranges from Unicode Standard Annex 11, https://www.unicode.org/reports/tr11/
pub fn broad(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF01..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1F64F | 0x1F900..=0x1F9FF | 0x20000..=0x3FFFD)
}

/// How many places a text takes on a terminal. A mark that sits on the letter before it takes none.
pub fn cells(s: &str) -> usize {
    s.chars().map(|c| if broad(c) { 2 } else if matches!(c, '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200D}' | '\u{FE0F}') { 0 } else { 1 }).sum()
}

/// Control characters, and those that turn the reading direction around.
pub fn steers(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}')
}

/// The same for every text inside an answer, the names of its fields included.
pub fn tidy_all(v: &mut Value) {
    match v {
        Value::String(s) if s.chars().any(|c| !(' '..='~').contains(&c)) => *s = tidy(s),
        Value::Array(a) => a.iter_mut().for_each(tidy_all),
        Value::Object(o) => {
            if o.keys().any(|k| tidy(k) != *k) {
                *o = std::mem::take(o).into_iter().map(|(k, v)| (tidy(&k), v)).collect();
            }
            o.values_mut().for_each(tidy_all);
        }
        _ => {}
    }
}

/// Writes a new file with one of these endings. Never replaces one, and never makes a hidden one.
/// The bytes go to a temporary file beside it first, so a stop in the middle leaves no half file
/// under the final name. A file that could not be written whole goes away again.
pub fn write_new(to: &str, endings: &[&str], bytes: &[u8]) -> Result<(), String> {
    may_write(to, endings)?;
    let path = Path::new(to);
    let (mut file, tmp) = match temp_beside(path) {
        Ok(x) => x,
        Err(e) => return Err(format!("{to}: {}", trouble(&e))),
    };
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_data()) {
        drop(file);
        let _ = fs::remove_file(&tmp);
        return Err(format!("{to}: {}. Nothing was written", trouble(&e)));
    }
    drop(file);
    publish(&tmp, path, bytes, to)
}

/// A free temporary name beside the final file, in the same folder so that publishing it is one step.
fn temp_beside(path: &Path) -> std::io::Result<(fs::File, PathBuf)> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    for _ in 0..100 {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(".{name}.{}.{n}.tmp", std::process::id()));
        match fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(file) => return Ok((file, tmp)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(ErrorKind::AlreadyExists, "could not make a temporary file"))
}

/// Makes the completed temporary file appear under its final name without replacing anything.
fn publish(tmp: &Path, to_path: &Path, bytes: &[u8], to: &str) -> Result<(), String> {
    publish_with_link(|a, b| fs::hard_link(a, b), tmp, to_path, bytes, to)
}

fn publish_with_link(
    link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
    tmp: &Path,
    to_path: &Path,
    bytes: &[u8],
    to: &str,
) -> Result<(), String> {
    let cleanup = |e: String| { let _ = fs::remove_file(tmp); e };
    match link(tmp, to_path) {
        Ok(()) => { let _ = fs::remove_file(tmp); Ok(()) }
        Err(e) => {
            if e.kind() == ErrorKind::AlreadyExists || fs::symlink_metadata(to_path).is_ok() {
                return Err(cleanup(taken(to)));
            }
            // FAT and some network drives have no hard links. Make the final file with create_new,
            // which still refuses to replace one that is already there.
            match fs::OpenOptions::new().write(true).create_new(true).open(to_path) {
                Ok(mut file) => {
                    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_data()) {
                        drop(file);
                        let _ = fs::remove_file(to_path);
                        return Err(cleanup(format!("{to}: {}. Nothing was written", trouble(&e))));
                    }
                    drop(file);
                    let _ = fs::remove_file(tmp);
                    Ok(())
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(cleanup(taken(to))),
                Err(e) => Err(cleanup(format!("{to}: {}", trouble(&e)))),
            }
        }
    }
}
fn taken(to: &str) -> String {
    format!("{to} already exists. Choose another name")
}
/// Says why a file could not be made there, before any work is done for it.
pub fn may_write(to: &str, endings: &[&str]) -> Result<(), String> {
    let path = Path::new(to);
    let (name, end) = (path.file_name().unwrap_or_default().to_string_lossy(), path.extension().unwrap_or_default().to_string_lossy().to_lowercase());
    if name.starts_with('.') || tidy(&name) != name || !endings.contains(&end.as_str()) {
        return Err(format!("{}: the new file needs a plain name ending in .{}", tidy(to), endings.join(" or .")));
    }
    if fs::symlink_metadata(path).is_ok() { return Err(taken(to)) }
    match path.parent().filter(|p| !p.as_os_str().is_empty() && !p.is_dir()) {
        Some(p) => Err(format!("{}: there is no folder {}. Make it first", tidy(to), p.display())),
        None => Ok(()),
    }
}

pub fn from_base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6 | v as u32) & 0xFF_FFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// The time now, as in 2026-12-22T17:05:09Z.
fn now() -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // Days since 1970 to a date, counting years from March so that leap days come last.
    let days = (s / 86_400) as i64 + 719_468;
    let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * day + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    format!("{:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z", year + era * 400 + (month <= 2) as i64, day - (153 * m + 2) / 5 + 1, s / 3600 % 24, s / 60 % 60, s % 60)
}

/// The run without its points, which are long.
pub(crate) fn summary(run: &Value) -> Value {
    let mut r = run.clone();
    for (i, s) in r["signals"].as_array_mut().into_iter().flatten().enumerate() {
        s["signal"] = json!(i);
        let v: Vec<f64> = s["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let (start, step) = (s["start_min"].as_f64().unwrap_or(0.0), s["step_min"].as_f64().unwrap_or(0.0));
        s["points"] = json!(v.len());
        s["end_min"] = json!(start + step * v.len().saturating_sub(1) as f64);
        s["lowest"] = json!(v.iter().cloned().fold(f64::MAX, f64::min));
        s["highest"] = json!(v.iter().cloned().fold(f64::MIN, f64::max));
        s["instrument_peaks"] = json!(s["vendor"].as_array().map_or(0, Vec::len));
        if let Some(o) = s.as_object_mut() {
            o.remove("values");
            o.remove("vendor");
            let axis = o.remove("axis").filter(|a| !a.is_null());
            o.insert("measured_in".into(), axis.unwrap_or(json!("min")));
        }
    }
    r
}

impl Session {
    /// Lets every run go again, and keeps who asks and who watches.
    pub fn fresh(&mut self) {
        *self = Session { agent: self.agent.take(), watch: self.watch.take(), guessed: self.guessed.take(), fence: self.fence.take(), ..Session::default() };
    }

    /// Between two files: says how far the work is, and stops it when nobody waits for it any more.
    pub fn step(&mut self, done: usize, of: usize) -> Result<(), String> {
        let go_on = self.watch.as_mut().is_none_or(|w| w(done, of));
        if go_on { Ok(()) } else { Err("stopped, because the call was cancelled".into()) }
    }

    /// What to use instead, by the name it has for whoever asks.
    pub fn instead(&self, tool: &str, command: &str) -> String {
        if self.agent.is_some() { format!("Use {tool}") } else { format!("Use isocratic {command}") }
    }

    /// The files that make up one run, traces first. A ChemStation run is a folder with one file per
    /// detector signal, and sometimes the report its own software made. An OpenLab result is a folder
    /// with one .dx per injection.
    fn parts(&self, file: &Path, injection: &Value) -> Result<Parts, String> {
        kept_in(file, self.fence.as_deref())?;
        if !file.is_dir() {
            return Ok(Parts { traces: vec![file.to_path_buf()], report: None, beside: vec![], injection: injection.clone() });
        }
        // Several files, but opened as one.
        if !masslynx_files(file).is_empty() {
            return Ok(Parts { traces: vec![file.to_path_buf()], report: None, beside: vec![], injection: injection.clone() });
        }
        let mut all: Vec<PathBuf> = fs::read_dir(file).map_err(|e| format!("{}: {}", file.display(), trouble(&e)))?.flatten().map(|e| e.path()).collect();
        all.sort();
        // Traces before spectra, so that a run keeps its name and fingerprint from its first trace.
        let of = |kind: &str| all.iter().filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(kind))).cloned().collect::<Vec<_>>();
        let traces = [of("ch"), of("uv")].concat();
        let name = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if traces.is_empty() {
            let runs = Self::runs_in(file);
            let k = match injection {
                Value::Null if runs.len() == 1 => Some(0),
                Value::String(s) => runs.iter().position(|p| name(p) == *s || p.file_stem().is_some_and(|n| n.to_string_lossy() == *s)).or_else(|| s.trim().parse::<usize>().ok()?.checked_sub(1)),
                v => v.as_u64().and_then(|v| (v as usize).checked_sub(1)),
            };
            return match k.and_then(|k| runs.get(k)) {
                Some(p) => Ok(Parts { traces: vec![p.clone()], report: None, beside: vec![], injection: Value::Null }),
                None if runs.is_empty() => {
                    let run = file.extension().is_some_and(|x| RUN_FOLDERS.iter().any(|e| x.eq_ignore_ascii_case(e)));
                    let waters = file.extension().is_some_and(|x| x.eq_ignore_ascii_case("raw"));
                    Err(format!("{}: {}", file.display(), if waters { "no trace of Waters MassLynx inside. A whole run has files such as _CHRO001.DAT and _FUNC001.IDX" } else if run { "no .ch or .dx trace and no .uv spectra inside" } else { return Err(format!("{}: this folder is not a run. {}, which lists what is in it", file.display(), self.instead("read_folder", "folder"))) }))
                }
                None => Err(format!("{}: this folder holds {} runs. Choose one with its number or name: {}", file.display(), runs.len(), runs.iter().enumerate().map(|(i, p)| format!("{} ({})", i + 1, name(p))).collect::<Vec<_>>().join(", "))),
            };
        }
        let named = |n: &str| all.iter().find(|p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n))).cloned();
        let beside = all.iter().filter(|p| !traces.contains(p)).map(name).collect();
        Ok(Parts { report: named("Result.xml").or_else(|| named("Report.TXT")), traces, beside, injection: injection.clone() })
    }

    /// The runs of an OpenLab result folder, in the order of their names.
    fn runs_in(folder: &Path) -> Vec<PathBuf> {
        let mut runs: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dx")) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"))).collect();
        runs.sort();
        runs
    }

    /// Everything a file or folder with several injections holds. Nothing when it is one run.
    pub fn inside(&mut self, file: &str) -> Result<Option<Value>, String> {
        let path = Path::new(file);
        let list: Vec<Value> = if path.is_dir() {
            Self::runs_in(path).iter().enumerate().map(|(i, p)| json!({ "injection": i + 1, "name": p.file_name().map(|n| n.to_string_lossy()) })).collect()
        } else {
            let v = self.engine.call("inside", Value::Null, &load(path, self.fence.as_deref())?).map_err(|e| format!("{file}: {e}"))?;
            v["injections"].as_array().into_iter().flatten().map(|i| {
                let mut o = json!({ "injection": i["number"], "name": i["name"] });
                if i["empty"] == true {
                    o["note"] = json!("holds no signal");
                }
                o
            }).collect()
        };
        Ok((list.iter().filter(|i| i["note"].is_null()).count() > 1).then(|| json!({ "file": path.file_name().map(|n| n.to_string_lossy()), "holds": format!("{} injections. Choose one by its number or name", list.len()), "injections": list })))
    }

    pub fn raw(&mut self, file: &str) -> Result<Value, String> {
        let (unit, injection) = (self.time_unit.clone(), self.injection.clone());
        self.raw_in(file, &unit, &injection)
    }

    fn raw_in(&mut self, file: &str, unit: &Value, injection: &Value) -> Result<Value, String> {
        // Only for a person at a terminal. The input of the server belongs to its protocol.
        if file == "-" && self.agent.is_none() {
            let bytes = stdin_bytes()?;
            return self.engine.call("open", json!({ "name": "standard input", "time_unit": unit, "injection": injection }), &bytes).map_err(|e| format!("standard input: {e}"));
        }
        if [".isocratic", ".json"].iter().any(|e| file.to_lowercase().ends_with(e)) {
            return Err(format!("{file}: this is a project, not one run. {}", self.instead("process_sequence", "process")));
        }
        let Parts { traces, report, beside, injection } = self.parts(Path::new(file), injection)?;
        let mut run = Value::Null;
        for path in traces {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let bytes = load(&path, self.fence.as_deref())?;
            run = self.engine.call("open", json!({ "name": name, "join": run["id"], "time_unit": unit, "injection": injection, "beside": if run.is_null() { json!(beside) } else { Value::Null } }), &bytes).map_err(|e| format!("{file}: {e}"))?;
            if let Some(note) = unit.as_str().and_then(|u| self.overruled(&name, &bytes, u, &run)) {
                run["notes"].as_array_mut().into_iter().for_each(|n| n.push(json!(note)));
            }
        }
        if let Some(r) = report {
            let mut v = self.engine.call("report", json!({ "run": run["id"] }), &load(&r, self.fence.as_deref())?)?;
            for (s, peaks) in run["signals"].as_array_mut().into_iter().flatten().zip(v["vendor"].as_array_mut().into_iter().flatten()) {
                s["vendor"] = peaks.take();
            }
        }
        Ok(run)
    }

    /// What to say when a unit was given for a file that has its own.
    fn overruled(&mut self, name: &str, bytes: &[u8], unit: &str, run: &Value) -> Option<String> {
        let own = self.engine.call("open", json!({ "name": name }), bytes).ok()?;
        let _ = self.engine.call("close", json!({ "id": own["id"] }), &[]);
        let open = own["notes"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|n| n.contains("minutes or seconds"));
        let step = |r: &Value| r["signals"][0]["step_min"].as_f64();
        let (a, b) = step(&own).zip(step(run))?;
        (!open && (a / b - 1.0).abs() > 1e-9).then(|| format!("The file itself says what its times are, and that is not {unit}. They were read as {unit} because you asked for it. Leave time_unit out unless you know that the file is wrong"))
    }

    pub fn id(run: &Value) -> u32 {
        run["id"].as_u64().map_or(0, |i| i as u32)
    }

    pub fn open(&mut self, file: &str) -> Result<Value, String> {
        if self.injection.is_null() && file != "-" {
            if let Some(list) = self.inside(file)? {
                return Ok(list);
            }
        }
        self.raw(file).map(|r| summary(&r))
    }

    /// Open one instrument file, or use the selected detector and embedded
    /// files of a project. Project paths use the same checks as process_sequence.
    pub fn selected(&mut self, file: &str, o: &Value) -> Result<(Value, Value), String> {
        if o["project_file"].is_null() {
            if file.is_empty() || !o["run"].is_null() { return Err("give file for one run, or project_file and run for a sequence".into()) }
            return Ok((self.raw(file)?, o["signal"].clone()));
        }
        if !file.is_empty() || !o["injection"].is_null() || !o["time_unit"].is_null() {
            return Err("use project_file and run without file, injection or time_unit".into());
        }
        let (p, home) = crate::tools::sequence_of(self, o)?;
        let count = p["runs"].as_array().map_or(0, Vec::len);
        let n = match o["run"].as_f64() {
            Some(n) if n >= 1.0 && n <= count as f64 => n as usize,
            None if count == 1 => 1,
            _ => return Err(format!("choose a project run from 1 to {count}")),
        };
        let (mut batch, mut notes) = self.prepare(&p, &home)?;
        let mut r = batch["runs"][n - 1].take();
        let signal = if o["signal"].is_null() { r["signal"].clone() } else { o["signal"].clone() };
        r["signals"] = self.signals.remove(&Self::id(&r)).ok_or("the run has no detector signals")?;
        r["notes"] = notes[n - 1].take();
        Ok((r, signal))
    }

    pub fn trace(&mut self, file: &str, o: &Value) -> Result<String, String> {
        let (r, signal) = self.selected(file, o)?;
        let s = &r["signals"][self.engine.which(Self::id(&r), &signal)?];
        let (a, d) = (s["start_min"].as_f64().unwrap_or(0.0), s["step_min"].as_f64().unwrap_or(0.0));
        let mut t = format!("{},{}\n", s["axis"].as_str().unwrap_or("minutes"), tidy(s["units"].as_str().unwrap_or("signal")));
        for (i, v) in s["values"].as_array().into_iter().flatten().enumerate() {
            let _ = writeln!(t, "{:.6},{v}", a + d * i as f64);
        }
        Ok(t)
    }

    /// Part of a trace in few enough points to read. Every stretch keeps its lowest and highest
    /// point, so a narrow peak cannot vanish.
    pub fn sketch(&mut self, file: &str, o: &Value) -> Result<Value, String> {
        let (r, signal) = self.selected(file, o)?;
        let i = self.engine.which(Self::id(&r), &signal)?;
        let s = &r["signals"][i];
        let v: Vec<f64> = s["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let (start, step) = (s["start_min"].as_f64().unwrap_or(0.0), s["step_min"].as_f64().unwrap_or(1.0));
        let near = |k: &str, other: f64| (((o[k].as_f64().unwrap_or(other) - start) / step).round().max(0.0) as usize).min(v.len() - 1);
        let (a, b) = (near("from", start), near("to", f64::MAX));
        if a >= b {
            return Err("that stretch holds no points".into());
        }
        let most = o["points"].as_f64().unwrap_or(400.0).clamp(10.0, 5000.0) as usize;
        let per = (2 * (b - a + 1)).div_ceil(most);
        let mut points: Vec<usize> = vec![];
        for (k, c) in v[a..=b].chunks(if per <= 2 { 1 } else { per }).enumerate() {
            let at = a + k * if per <= 2 { 1 } else { per };
            let by = |x: &(usize, &f64), y: &(usize, &f64)| x.1.total_cmp(y.1);
            let (lo, hi) = (c.iter().enumerate().min_by(by).map_or(0, |x| x.0), c.iter().enumerate().max_by(by).map_or(0, |x| x.0));
            points.push(at + lo.min(hi));
            if lo != hi {
                points.push(at + lo.max(hi));
            }
        }
        let list: Vec<Value> = points.iter().map(|&k| json!([((start + k as f64 * step) * 1e5).round() / 1e5, v[k]])).collect();
        Ok(json!({ "file": r["file"], "signal": i, "name": s["name"], "units": s["units"], "measured_in": s["axis"].as_str().unwrap_or("min"), "of_points": b - a + 1, "points": list }))
    }

    pub fn peaks(&mut self, file: &str, o: &Value) -> Result<Value, String> {
        let r = self.raw(file)?;
        let method = json!({ "integration": settings(o), "void_min": o["void"] });
        let item = json!({ "id": r["id"], "signal": o["signal"], "edits": if o["edits"].is_array() { o["edits"].clone() } else { json!([]) } });
        let mut v = self.engine.call("process", json!({ "method": method, "runs": [item] }), &[])?;
        let edits = changes::what_edits_did(&mut self.engine, &method, &[item], &v)?;
        let mut run = v["runs"][0].take();
        if !edits.is_empty() {
            run["edits"] = json!(edits.into_iter().map(|mut e| { e.as_object_mut().map(|o| o.remove("run")); e }).collect::<Vec<_>>());
        }
        run.as_object_mut().map(|o| o.remove("id"));
        let i = self.engine.which(Self::id(&r), &o["signal"])?;
        (run["signal"], run["units"]) = (r["signals"][i]["name"].clone(), r["signals"][i]["units"].clone());
        (run["peak_width_min"], run["widening"]) = (v["peak_width_min"].take(), v["widening"].take());
        if let Some(notes) = r["notes"].as_array().filter(|n| !n.is_empty()) {
            run["file_notes"] = json!(notes);
        }
        if let Some(o) = run.as_object_mut() {
            // One run by itself has no compounds, amounts or limits.
            o.remove("amounts");
            o.remove("checks");
        }
        (run["measured_in"], run["area_unit"]) = (json!(r["signals"][i]["axis"].as_str().unwrap_or("min")), json!(area_unit(&r["signals"][i])));
        if !r["marks"].is_null() {
            run["marks"] = r["marks"].clone();
        }
        Ok(run)
    }

    /// The built-in sequence as a project like any other.
    pub fn demo_project() -> Result<Value, String> {
        let d = Engine::default().call("demo", Value::Null, &[])?;
        let runs: Vec<Value> = d["runs"].as_array().into_iter().flatten().enumerate().map(|(i, r)| json!({ "file": r["run"]["file"], "demo": i, "role": r["role"], "amount": r["amount"] })).collect();
        Ok(json!({ "method": d["method"], "runs": runs }))
    }

    pub fn demo(&mut self) -> Result<Value, String> {
        self.process(&Self::demo_project()?, Path::new("."))
    }

    /// Opens every file a project names and checks each against its stored fingerprint.
    /// A project written by hand that says nothing about a dilution gets the one its file states.
    fn gather(&mut self, p: &Value, home: &Path) -> Result<(Vec<Value>, Vec<String>), String> {
        let by_hand = !has_trail(p);
        let mut demo: Option<Value> = None;
        let (mut runs, mut changed) = (vec![], vec![]);
        let all = p["runs"].as_array().ok_or("the project lists no runs")?;
        for (n, r) in all.iter().enumerate() {
            self.step(n, all.len())?;
            let name = r["file"].as_str().ok_or("a run has no file name")?;
            // Injections of one archive share its bytes.
            let bytes = r["data"].as_str().or_else(|| p["runs"][r["data_from"].as_u64()? as usize]["data"].as_str());
            let mut opened = if let Some(d) = bytes {
                self.engine.call("open", json!({ "name": name, "time_unit": r["time_unit"], "injection": r["injection"], "beside": r["beside"] }), &from_base64(d).ok_or_else(|| format!("{name}: stored data is damaged"))?)?
            } else if let Some(i) = r["demo"].as_u64() {
                if demo.is_none() {
                    demo = Some(self.engine.call("demo", Value::Null, &[])?);
                }
                demo.as_ref().map(|d| d["runs"][i as usize]["run"].clone()).filter(|v| !v.is_null()).ok_or("no such demo run")?
            } else {
                self.raw_in(&home.join(r["path"].as_str().unwrap_or(name)).to_string_lossy(), &r["time_unit"], &r["injection"])?
            };
            if r["sha256"].as_str().is_some_and(|h| opened["sha256"] != h) {
                changed.push(name.to_string());
            }
            for part in r["also"].as_array().into_iter().flatten() {
                let file = part["file"].as_str().unwrap_or("file");
                let bytes = part["data"].as_str().and_then(from_base64).ok_or_else(|| format!("{file}: stored data is damaged"))?;
                let run = self.engine.call("open", json!({ "name": file, "join": opened["id"] }), &bytes)?;
                opened["signals"] = run["signals"].clone();
                opened["notes"] = run["notes"].clone();
                if run["also"].as_array().and_then(|a| a.last()).is_none_or(|p| p["sha256"] != part["sha256"]) {
                    changed.push(file.to_string());
                }
            }
            if r["bands"].as_array().is_some_and(|b| !b.is_empty()) {
                let made = self.engine.call("bands", json!({ "run": opened["id"], "bands": r["bands"] }), &[])?;
                let first = made["first"].as_u64().unwrap_or(0) as usize;
                if let Some(all) = opened["signals"].as_array_mut() {
                    all.truncate(first);
                    all.extend(made["signals"].as_array().into_iter().flatten().cloned());
                }
            }
            self.prints.insert(Self::id(&opened), std::iter::once(&opened["sha256"]).chain(opened["also"].as_array().into_iter().flatten().map(|a| &a["sha256"])).cloned().collect());
            self.signals.insert(Self::id(&opened), opened["signals"].take());
            let mut item: Value = r.as_object().into_iter().flatten().filter(|(k, _)| *k != "data" && *k != "also").map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>().into();
            item["id"] = opened["id"].clone();
            let sample = matches!(r["role"].as_str(), None | Some("" | "unknown" | "sample"));
            let made = r["prep"]["volumes"].as_array().is_some_and(|v| v.iter().any(Value::is_array));
            if let Some(d) = opened["hints"]["dilution"].as_f64().filter(|d| *d > 0.0 && *d != 1.0 && by_hand && sample && !made && r["dilution"].is_null()) {
                item["dilution"] = json!(d);
            }
            // Notes made while reading belong to the run, or nobody would see them.
            item["file_notes"] = opened["notes"].take();
            runs.push(item);
        }
        Ok((runs, changed))
    }

    /// What the engine needs for this project, once it is clear that nothing in it was changed, and
    /// what reading each file had to say.
    fn prepare(&mut self, p: &Value, home: &Path) -> Result<(Value, Vec<Value>), String> {
        schema::check_project(p, "project")?;
        self.sealed(p)?;
        let (mut runs, changed) = self.gather(p, home)?;
        if !changed.is_empty() {
            return Err(format!("these files changed since the project was saved: {}", changed.join(", ")));
        }
        let read = runs.iter_mut().map(|r| r.as_object_mut().and_then(|o| o.remove("file_notes")).unwrap_or(json!([]))).collect();
        let method = p.get("method").filter(|m| !m.is_null()).cloned().unwrap_or(json!({}));
        Ok((json!({ "method": method, "runs": runs, "saved": has_trail(p) }), read))
    }
    pub fn ready(&mut self, p: &Value, home: &Path) -> Result<Value, String> {
        self.prepare(p, home).map(|(ask, _)| ask)
    }

    /// Works a project through. Runs are numbered from 1 in the order they are listed.
    pub fn process(&mut self, p: &Value, home: &Path) -> Result<Value, String> {
        self.sequence(p, home).map(|(v, _)| v)
    }

    /// The same, with the engine's own number for each run, for whoever needs its signals.
    pub fn sequence(&mut self, p: &Value, home: &Path) -> Result<(Value, Vec<u32>), String> {
        let (ask, read) = self.prepare(p, home)?;
        let mut v = self.engine.call("process", ask.clone(), &[])?;
        let runs = ask["runs"].as_array().cloned().unwrap_or_default();
        let edits = changes::what_edits_did(&mut self.engine, &ask["method"], &runs, &v)?;
        let ids: Vec<u32> = runs.iter().map(Self::id).collect();
        brief::number_runs(&mut v, &ids);
        let axis = v.as_object_mut().and_then(|o| o.remove("axis")).unwrap_or_default();
        if axis.is_string() {
            v["measured_in"] = axis.clone();
        }
        for (((run, notes), item), said) in v["runs"].as_array_mut().into_iter().flatten().zip(read).zip(&runs).zip(p["runs"].as_array().into_iter().flatten()) {
            let i = self.engine.which(Self::id(item), &item["signal"])?;
            let s = &self.signals[&Self::id(item)][i];
            (run["signal"], run["units"]) = (s["name"].clone(), s["units"].clone());
            run["area_unit"] = json!(area_unit(s));
            if s["axis"].is_string() {
                run["measured_in"] = s["axis"].clone();
            } else if axis.is_string() {
                run["measured_in"] = json!("min");
            }
            if notes.as_array().is_some_and(|n| !n.is_empty()) {
                run["file_notes"] = notes;
            }
            if said["dilution"].is_null() && !item["dilution"].is_null() {
                if let Some(n) = run["notes"].as_array_mut() {
                    n.push(json!(format!("Diluted {} times, as the file says. Set \"dilution\" to change that", item["dilution"])));
                }
                run["dilution"] = item["dilution"].clone();
            }
        }
        if !edits.is_empty() {
            v["edits"] = json!(edits);
        }
        v["failed_checks"] = json!(brief::failed_checks(&v));
        if let Some(unit) = p["method"]["calibration"]["unit"].as_str() {
            v["amount_unit"] = json!(unit);
        }
        Ok((v, ids))
    }

    /// Refuses a sealed project that was changed behind the back of its trail.
    pub fn sealed(&mut self, p: &Value) -> Result<(), String> {
        if has_trail(p) {
            if let Some(problem) = self.engine.call("verify", p.clone(), &[])?["problem"].as_str() {
                return Err(format!("this project cannot be trusted: {problem}. If you changed it on purpose, take out its \"trail\" and save it as a new project. The new trail will say so"));
            }
        }
        Ok(())
    }

    /// Writes a project that opens in the app with every file inside it and its own audit trail, for
    /// a person to look through. Never replaces a file.
    /// `wanted` are changes to make first. The trail names whoever asked: an agent always as an
    /// agent, whatever it says about the person it works for.
    pub fn save(&mut self, p: &Value, home: &Path, to: &str, for_person: Option<&str>, wanted: &Value) -> Result<Value, String> {
        may_write(to, &["isocratic"])?;
        self.sealed(p)?;
        let lost = lost_trail(p);
        let mut trail: Vec<Value> = p["trail"].as_array().cloned().unwrap_or_default();
        let (mut changed, mut made) = (p.clone(), vec![]);
        if wanted.is_array() {
            made = changes::apply(&mut changed, wanted)?;
            // The old seal does not fit the changed project. It is sealed anew below.
            changed.as_object_mut().map(|o| o.remove("trail"));
        }
        let p = &changed;
        let (result, ids) = self.sequence(p, home)?;
        let who = self.agent.as_ref().map_or("command line".into(), |a| format!("agent: {}", a.name));
        let (agent, person) = (self.agent.clone(), for_person.map(tidy));
        let mut add = |s: &mut Self, action: &str, detail: String, contents: Value| -> Result<(), String> {
            let mut entry = json!({ "action": action, "detail": detail, "who": who, "when": now(), "engine": isocratic_core::VERSION });
            if let Some(a) = &agent {
                entry["agent"] = json!({ "name": a.name, "version": a.version, "name_is": "claimed" });
            }
            if let Some(person) = &person {
                entry["for"] = json!(person);
            }
            if contents.is_string() {
                entry["contents"] = contents;
            }
            let last = trail.last().map_or(json!(""), |t| t["hash"].clone());
            trail.push(s.engine.call("record", json!({ "previous": last, "entry": entry }), &[])?);
            Ok(())
        };
        // The app writes the same when it opens such a file. Saving again cannot hide it.
        if lost {
            add(self, "Opened with a problem", "it has no audit trail, so nothing shows whether it was changed".into(), Value::Null)?;
        }
        let mut runs: Vec<Value> = vec![];
        for ((r, done), id) in p["runs"].as_array().into_iter().flatten().zip(result["runs"].as_array().into_iter().flatten()).zip(ids) {
            let mut r = r.clone();
            // What the file said and the sums used has to be in the project too.
            // A dilution the project already gave is not the file speaking.
            if r["dilution"].is_null() && done["dilution"].as_f64().is_some_and(|d| d != 1.0) {
                r["dilution"] = done["dilution"].clone();
                add(self, "Set dilution", format!("{}: {} times, as the file says", done["file"].as_str().unwrap_or(""), done["dilution"]), Value::Null)?;
            }
            if r["data"].is_null() && r["data_from"].is_null() && r["demo"].is_null() {
                let file = home.join(r["path"].as_str().or(r["file"].as_str()).unwrap_or_default());
                let Parts { traces, report, beside, injection } = self.parts(&file, &r["injection"])?;
                if report.is_some() {
                    let run = self.raw_in(&file.to_string_lossy(), &Value::Null, &Value::Null)?;
                    r["vendor"] = run["signals"].as_array().into_iter().flatten().map(|s| s.get("vendor").cloned().unwrap_or(json!([]))).collect();
                }
                let folder = (file.is_dir() && traces[0] != file).then(|| file.file_name().map(|n| format!("{}/", n.to_string_lossy()))).flatten().unwrap_or_default();
                let mut parts = vec![];
                for t in &traces {
                    let (name, bytes) = (format!("{folder}{}", t.file_name().unwrap_or_default().to_string_lossy()), load(t, self.fence.as_deref())?);
                    let opened = self.engine.call("open", json!({ "name": name, "injection": injection, "beside": beside }), &bytes)?;
                    if parts.is_empty() {
                        for k in ["injection", "beside"] {
                            r.as_object_mut().map(|o| if opened[k].is_null() { o.remove(k) } else { o.insert(k.into(), opened[k].clone()) });
                        }
                    }
                    parts.push(json!({ "file": name, "sha256": opened["sha256"], "data": to_base64(&bytes) }));
                    self.engine.call("close", json!({ "id": opened["id"] }), &[])?;
                }
                let list: Vec<String> = parts.iter().map(|x| format!("{} ({})", x["file"].as_str().unwrap_or(""), &x["sha256"].as_str().unwrap_or("")[..12])).collect();
                let first = parts.remove(0);
                // The numbers in this project came from the first reading. This is the second.
                if !self.prints[&id].iter().eq(std::iter::once(&first).chain(&parts).map(|x| &x["sha256"])) {
                    return Err(format!("{} changed while it was being read. Is the run still going? Nothing was saved", file.display()));
                }
                (r["file"], r["sha256"], r["data"], r["also"]) = (first["file"].clone(), first["sha256"].clone(), first["data"].clone(), json!(parts));
                r.as_object_mut().map(|o| o.remove("path"));
                // The archive itself is kept once, with the first of its injections.
                if let Some(i) = runs.iter().position(|x| x["sha256"] == r["sha256"] && x["data"].is_string()).filter(|_| !r["injection"].is_null()) {
                    r["data"] = Value::Null;
                    r.as_object_mut().map(|o| o.remove("data"));
                    r["data_from"] = json!(i);
                }
                add(self, "Open file", list.join(", "), Value::Null)?;
            }
            runs.push(r);
        }
        let method = p.get("method").cloned().unwrap_or(json!({}));
        let sealed = self.engine.call("seal", json!({ "method": method, "runs": runs }), &[])?;
        for text in changes::in_words(made, &result) {
            add(self, "Change", text, Value::Null)?;
        }
        let by = format!("Prepared by {}{}", self.agent.as_ref().map_or("command line".into(), |a| format!("the agent {}", a.name)), for_person.map_or(String::new(), |f| format!(" for {}", tidy(f))));
        add(self, "Save project", by, sealed["contents"].clone())?;
        let path = Path::new(to);
        let name = path.file_stem().map_or("Project".into(), |n| n.to_string_lossy().into_owned());
        let body = json!({ "format": "isocratic-project", "version": 1, "name": name, "method": method, "runs": runs, "trail": trail });
        write_new(to, &["isocratic"], body.to_string().as_bytes())?;
        Ok(json!({ "saved": to, "runs": runs.len(), "passed": result["passed"], "failed": result["failed"], "trail_entries": trail.len() }))
    }

    /// A project from a file, or the built-in one when that is called for and no such file is there.
    pub fn project(&self, file: &str) -> Result<Value, String> {
        if file == "demo" && !Path::new(file).exists() {
            return Self::demo_project();
        }
        self.json(file, "project")
    }

    /// A project or a plan. Both are JSON written by a person or a program.
    pub fn json(&self, file: &str, what: &str) -> Result<Value, String> {
        if file == "-" && self.agent.is_none() {
            return serde_json::from_slice(&stdin_bytes()?).map_err(|e| format!("standard input: expected JSON for {what}: {e}"));
        }
        let path = Path::new(file);
        let run = path.extension().is_some_and(|x| RUNS.iter().chain(&RUN_FOLDERS).any(|e| x.eq_ignore_ascii_case(e)));
        if path.is_dir() || run && path.exists() {
            return Err(format!("{file}: this is {}, not a {what}. A {what} is a .json file, and isocratic help {what} shows one", if run { "one run" } else { "a folder" }));
        }
        // Named in the call itself, so it may lie anywhere.
        serde_json::from_slice(&load(path, None)?).map_err(|e| format!("{file}: this is not a {what}, because it is not JSON: {e}"))
    }

    pub fn verify_file(&mut self, file: &str) -> Result<Value, String> {
        let p = self.project(file)?;
        self.verify(&p, file)
    }

    /// The same for a project that was read already, so that what is checked is what was read.
    pub fn verify(&mut self, p: &Value, file: &str) -> Result<Value, String> {
        if lost_trail(p) {
            return Err("cannot vouch for this project: Isocratic saved it with an audit trail, and that is gone".into());
        }
        if !has_trail(p) {
            return Err(format!("{file}: this project was never saved by Isocratic, so it has no audit trail to check. Nothing speaks against it, and nothing vouches for it"));
        }
        let (_, changed) = self.gather(p, Path::new(file).parent().unwrap_or(Path::new(".")))?;
        let sound = self.engine.call("verify", p.clone(), &[])?;
        let mut problems: Vec<String> = sound["problem"].as_str().map(String::from).into_iter().collect();
        if !changed.is_empty() {
            problems.push(format!("these files changed: {}", changed.join(", ")));
        }
        if !problems.is_empty() {
            return Err(format!("cannot vouch for this project: {}", problems.join(". Also, ")));
        }
        let trail = p["trail"].as_array().map_or(&[][..], Vec::as_slice);
        // Problems found when it was opened earlier stay in the trail for good.
        let earlier: Vec<&Value> = trail.iter().filter(|t| t["entry"]["action"] == "Opened with a problem").map(|t| &t["entry"]["detail"]).collect();
        Ok(json!({ "intact": true, "entries": trail.len(), "files": p["runs"].as_array().map_or(0, Vec::len), "earlier_problems": earlier }))
    }

    pub fn compare(&mut self, file: &str, o: &Value) -> Result<Value, String> {
        let r = self.raw(file)?;
        let mut v = self.engine.call("compare", json!({ "run": r["id"], "integration": settings(o) }), &[])?;
        v["measured_in"] = json!(r["signals"][0]["axis"].as_str().unwrap_or("min"));
        Ok(v)
    }
}

/// Whether a program wrote this project. One written by hand has no trail yet.
fn has_trail(p: &Value) -> bool {
    p["trail"].as_array().is_some_and(|t| !t.is_empty())
}

/// A file in the shape Isocratic saves always came with a trail. Without one, somebody took it out.
fn lost_trail(p: &Value) -> bool {
    p["format"] == "isocratic-project" && !has_trail(p)
}

/// The options of `peaks` as the engine's own settings. What is not given stays automatic.
pub fn settings(o: &Value) -> Value {
    let mut set = json!({});
    for (word, field) in [("width", "peak_width_min"), ("widening", "widening"), ("from", "from_min"), ("to", "to_min"), ("min_height", "min_height"), ("slope", "slope"), ("overlap", "overlap"), ("dips", "dips")] {
        if !o[word].is_null() {
            set[field] = o[word].clone();
        }
    }
    set
}

/// What a person wants to see first, in this order. Other fields follow by name.
const ORDER: [&str; 55] = [
    "file", "injection", "holds", "measured_in", "area_unit", "at", "run", "action", "compound", "sample", "format", "method", "signal", "name", "peak", "retention_min", "amount", "content", "label_claim", "percent_of_label", "back", "response", "their_area", "our_area", "area_difference_percent", "on_their_baseline_percent", "height_difference_percent", "area_share_percent",
    "error_percent", "area", "area_percent", "height", "width_half_min", "kind", "resolution", "tailing", "asymmetry", "plates", "signal_to_noise", "retention_factor", "start_min", "end_min", "check", "value", "limit", "at_least", "pass",
    "units", "points", "lowest", "highest", "count", "mean", "rsd_percent", "peaks",
];
/// Detail for programs. `--json` has all of it.
const HIDDEN: [&str; 16] = ["nms", "id", "sha256", "baseline", "baseline_curve", "outline", "noise_span", "noise_widths", "peak_to_valley", "shoulders", "engine", "hints", "also", "gaps", "zero", "bracket"];

/// Readable text for the terminal: lists of alike objects become tables, with longer remarks below.
pub fn plain(v: &Value) -> String {
    let mut out = String::new();
    let mut v = v.clone();
    // Asked with get, since a list has no field to reach into.
    for a in v.get_mut("runs").and_then(Value::as_array_mut).into_iter().flatten().flat_map(|r| r["amounts"].as_array_mut().into_iter().flatten()).filter_map(Value::as_object_mut) {
        // The content belongs in the same row as the amount it comes from.
        if let Some(Value::Object(p)) = a.remove("prepared") {
            a.extend(p.into_iter().map(|(k, x)| if k == "sum" { (k, json!([x])) } else { (k, x) }));
        }
    }
    write_plain(&v, 0, &mut out);
    out
}

fn cell(v: &Value) -> String {
    match v {
        Value::Null => "".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0);
            // Three places suit most numbers here. Small ones keep three digits that say something.
            if f == 0.0 { "0".into() } else if f.abs() >= 1000.0 { format!("{f:.0}") } else if f.abs() >= 0.1 { format!("{f:.3}") } else if f.abs() >= 1e-5 { format!("{f:.*}", (2.0 - f.abs().log10().floor()) as usize) } else { format!("{f:.2e}") }
        }
        Value::Array(a) => a.iter().map(cell).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    }
}

/// Percentages need no more than two places, however small.
fn named(key: &str, v: &Value) -> String {
    match v.as_f64() {
        Some(f) if key.ends_with("percent") => format!("{:.2}", if f.abs() < 0.005 { 0.0 } else { f }),
        _ => cell(v),
    }
}

fn is_table(v: &Value) -> bool {
    v.as_array().is_some_and(|a| a.first().is_some_and(Value::is_object))
}

fn sorted<'a>(keys: impl Iterator<Item = &'a String>) -> Vec<&'a str> {
    let mut keys: Vec<&str> = keys.map(String::as_str).filter(|k| !HIDDEN.contains(k)).collect();
    // "retention_ml" stands where "retention_min" would.
    let same = |o: &str, k: &str| o == k || o.strip_suffix("_min").is_some_and(|o| k.strip_prefix(o).is_some_and(|e| matches!(e, "_ml" | "_cv" | "_ul")));
    keys.sort_by_key(|k| ORDER.iter().position(|o| same(o, k)).unwrap_or(ORDER.len()));
    keys.dedup();
    keys
}

fn write_plain(v: &Value, pad: usize, out: &mut String) {
    let gap = " ".repeat(pad);
    match v {
        Value::Object(o) => {
            let nested = |x: &Value| x.is_object() || is_table(x);
            let keys = sorted(o.keys());
            for k in keys.iter().filter(|k| !nested(&o[**k]) && !o[**k].is_null()) {
                match o[*k].as_array().filter(|a| a.iter().any(Value::is_string)) {
                    Some(a) => a.iter().for_each(|t| { let _ = writeln!(out, "{gap}{k}: {}", cell(t)); }),
                    None if o[*k].as_array().is_some_and(Vec::is_empty) => {}
                    None => { let _ = writeln!(out, "{gap}{k}: {}", named(k, &o[*k])); }
                }
            }
            for k in keys.iter().filter(|k| nested(&o[**k])) {
                let _ = writeln!(out, "{gap}{k}");
                write_plain(&o[*k], pad + 2, out);
            }
        }
        Value::Array(a) => {
            let flat = a.iter().all(|x| x.as_object().is_some_and(|o| o.values().all(|y| !y.is_object() && !is_table(y))));
            if !flat {
                for x in a {
                    write_plain(x, pad, out);
                    out.push('\n');
                }
                return;
            }
            let mut all: Vec<&String> = a.iter().filter_map(Value::as_object).flat_map(|o| o.keys()).collect();
            all.sort();
            all.dedup();
            let wordy = |k: &str| a.iter().any(|x| x[k].as_array().is_some_and(|l| l.iter().any(Value::is_string)));
            let bare = |k: &str| a.iter().all(|x| x[k].is_null() || x[k] == json!([]) || k == "manual" && x[k] == false);
            let (long, keys): (Vec<&str>, Vec<&str>) = sorted(all.into_iter()).into_iter().filter(|k| !bare(k)).partition(|k| wordy(k));
            let rows: Vec<Vec<String>> = a.iter().map(|x| keys.iter().map(|k| named(k, &x[*k])).collect()).collect();
            let wide: Vec<usize> = keys.iter().enumerate().map(|(i, k)| rows.iter().map(|r| cells(&r[i])).max().unwrap_or(0).max(k.len())).collect();
            let line = |c: &[String]| c.iter().zip(&wide).map(|(s, w)| " ".repeat(w.saturating_sub(cells(s))) + s).collect::<Vec<_>>().join("  ");
            let _ = writeln!(out, "{gap}{}", line(&keys.iter().map(|k| k.to_string()).collect::<Vec<_>>()).trim_end());
            for r in &rows {
                let _ = writeln!(out, "{gap}{}", line(r).trim_end());
            }
            for (x, r) in a.iter().zip(&rows) {
                for text in long.iter().flat_map(|k| x[*k].as_array().into_iter().flatten()) {
                    let _ = writeln!(out, "{gap}  {} {}: {}", keys.first().unwrap_or(&""), r.first().map_or("", String::as_str), cell(text));
                }
            }
        }
        x => {
            let _ = writeln!(out, "{gap}{}", cell(x));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_files_come_back_byte_for_byte() {
        for n in 0..70 {
            let b: Vec<u8> = (0..n).map(|i| (i * 37 + n) as u8).collect();
            assert_eq!(from_base64(&to_base64(&b)).unwrap(), b);
        }
        assert_eq!(to_base64(b"Man"), "TWFu");
        assert_eq!(to_base64(b"M"), "TQ==");
    }

    /// The instrument is still writing. The numbers, and the file kept beside them, are one reading.
    #[test]
    fn a_file_that_changes_between_two_readings_is_not_saved() {
        let home = std::env::temp_dir().join(format!("isocratic-changes-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let text = |high: f64| (0..600).map(|i| { let t = i as f64 / 100.0; format!("{t},{}\n", high * (-0.5 * ((t - 3.0) / 0.05).powi(2)).exp()) }).fold("Time (min),mAU\n".to_string(), |a, b| a + &b);
        for f in ["a.csv", "b.csv"] { fs::write(home.join(f), text(50.0)).unwrap() }
        let (to, first, p) = (home.join("x.isocratic"), home.join("a.csv"), json!({ "runs": [{ "file": "a.csv" }, { "file": "b.csv" }] }));
        // The first run is written again just before the second one is read.
        let mut s = Session { watch: Some(Box::new(move |done, _| { if done == 1 { fs::write(&first, text(60.0)).unwrap() } true })), ..Session::default() };
        let said = s.save(&p, &home, &to.to_string_lossy(), None, &Value::Null).unwrap_err();
        assert!(said.contains("a.csv changed while it was being read") && !to.exists(), "{said}");
        Session::default().save(&p, &home, &to.to_string_lossy(), None, &Value::Null).unwrap();
        assert!(to.exists());
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn small_numbers_keep_their_digits() {
        for (v, want) in [(0.0, "0"), (12.3456, "12.346"), (0.012345, "0.0123"), (0.00012345, "0.000123"), (12345.6, "12346"), (1e-9, "1.00e-9")] {
            assert_eq!(cell(&json!(v)), want);
        }
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        all.sort();
        all
    }

    #[test]
    fn a_new_file_is_written_beside_then_published() {
        let dir = std::env::temp_dir().join(format!("isocratic-write-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let to = dir.join("out.csv");
        write_new(to.to_str().unwrap(), &["csv"], b"a,b\n1,2\n").unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"a,b\n1,2\n");
        assert_eq!(names_in(&dir), ["out.csv"], "no temporary file stays behind");
        // An existing file is never replaced, and a failed write leaves no temporary file.
        let before = fs::read(&to).unwrap();
        let said = write_new(to.to_str().unwrap(), &["csv"], b"other").unwrap_err();
        assert!(said.contains("already exists"), "{said}");
        assert_eq!(fs::read(&to).unwrap(), before);
        assert_eq!(names_in(&dir), ["out.csv"]);
        // A hard link that is not possible falls back to a new file made with create_new.
        let tmp = dir.join(".tmp-test");
        fs::write(&tmp, b"from fallback").unwrap();
        let fallback = dir.join("fallback.csv");
        let nope = |_: &Path, _: &Path| Err(std::io::Error::new(ErrorKind::Unsupported, "no hard links here"));
        publish_with_link(nope, &tmp, &fallback, b"from fallback", fallback.to_str().unwrap()).unwrap();
        assert_eq!(fs::read(&fallback).unwrap(), b"from fallback");
        assert!(!tmp.exists(), "the temporary file is cleaned up");
        // The fallback also refuses to replace a file that is already there.
        let tmp = dir.join(".tmp-test");
        fs::write(&tmp, b"new").unwrap();
        let said = publish_with_link(|_: &Path, _: &Path| Err(std::io::Error::new(ErrorKind::Unsupported, "no hard links here")), &tmp, &fallback, b"new", fallback.to_str().unwrap()).unwrap_err();
        assert!(said.contains("already exists"), "{said}");
        assert_eq!(fs::read(&fallback).unwrap(), b"from fallback");
        assert!(!tmp.exists());
        // A link that finds the final name taken takes nothing away.
        let tmp = dir.join(".tmp-test");
        fs::write(&tmp, b"new").unwrap();
        let said = publish(&tmp, &fallback, b"new", fallback.to_str().unwrap()).unwrap_err();
        assert!(said.contains("already exists"), "{said}");
        assert_eq!(fs::read(&fallback).unwrap(), b"from fallback");
        assert!(!tmp.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
