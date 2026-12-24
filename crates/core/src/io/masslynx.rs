//! Runs of Waters MassLynx. A run is a folder whose name ends in .raw, with a file for every trace
//! and two for every scanning detector. It arrives here as a zip of the files that matter, packed by
//! `pack` or by whoever sent the folder. The mass spectra stay where they are.
use super::{agilent_uv::set_times, le, listed, trace, zip::{Part, Zip}, Read, ReadError};
use crate::model::{Signal, Spectra};

const ROOM: usize = 512 << 20;
/// The kind of function that is a diode array, in the low five bits of its record.
const DIODES: usize = 12;
/// Bytes of one function in _FUNCTNS.INF, and of one scan in an .IDX file.
const FUNCTION: usize = 416;
const SCAN: usize = 22;
/// The files are numbered with three digits.
const MOST: usize = 999;

fn base(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or("")
}

/// The number in `_CHRO012.DAT` and its like.
fn numbered(name: &str, start: &str, end: &str) -> Option<usize> {
    let n = base(name).to_ascii_uppercase();
    n.strip_prefix(start)?.strip_suffix(end)?.parse().ok().filter(|n| *n > 0)
}

/// Whether a list of files is that of a run.
pub fn is_run<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    names.into_iter().any(|n| base(n).eq_ignore_ascii_case("_FUNCTNS.INF") || numbered(n, "_CHRO", ".DAT").or_else(|| numbered(n, "_FUNC", ".IDX")).is_some())
}

/// What a scanning detector is: a diode array or not. Without the list of functions, a diode array
/// is told by its files: every scan holds as many pairs as the one before.
fn is_diodes(k: usize, functions: Option<&[u8]>, idx: usize, dat: usize) -> bool {
    match functions.filter(|f| !f.is_empty()) {
        Some(f) => le(f, (k - 1) * FUNCTION, 2).is_some_and(|w| w & 31 == DIODES),
        None => idx >= 2 * SCAN && dat > 0 && dat.is_multiple_of(idx / SCAN * 6) && (10..=2000).contains(&(dat / (idx / SCAN * 6))),
    }
}

/// Which files of a folder are needed, given their names and sizes and what is in _FUNCTNS.INF.
/// The mass spectra are not, and they can be gigabytes.
pub fn wanted(files: &[(String, usize)], functions: &[u8]) -> Vec<usize> {
    let size = |k: usize, end: &str| files.iter().find(|f| numbered(&f.0, "_FUNC", end) == Some(k)).map_or(0, |f| f.1);
    let mut out: Vec<usize> = (0..files.len()).filter(|i| {
        let name = &files[*i].0;
        let part = |end: &str| numbered(name, "_FUNC", end);
        ["_CHROMS.INF", "_HEADER.TXT", "_FUNCTNS.INF"].iter().any(|n| base(name).eq_ignore_ascii_case(n))
            || numbered(name, "_CHRO", ".DAT").is_some()
            || part(".IDX").is_some_and(|k| functions.is_empty() || is_diodes(k, Some(functions), 0, 0))
            || part(".DAT").is_some_and(|k| is_diodes(k, Some(functions), size(k, ".IDX"), size(k, ".DAT")))
    }).collect();
    // Always the same order, so that the same run has the same fingerprint.
    out.sort_by_key(|i| base(&files[*i].0).to_ascii_uppercase());
    out
}

/// The needed files of a folder as one file, which is what a project keeps and what gets a fingerprint.
pub fn pack<B: AsRef<[u8]>>(files: Vec<(String, B)>) -> Result<Vec<u8>, String> {
    let named: Vec<(String, B)> = files.into_iter().map(|(n, b)| (base(&n).to_string(), b)).collect();
    super::zip::pack(&named, false)
}

/// The runs in an archive, by the folders their files lie in.
pub fn runs(z: &Zip) -> Vec<String> {
    let mut all: Vec<String> = z.parts.iter().filter(|p| !p.base().starts_with("._") && is_run([p.name.as_str()])).map(|p| p.name[..p.name.len() - p.base().len()].to_string()).collect();
    all.sort();
    all.dedup();
    all
}

/// Windows-1252, as far as units and names need it.
fn latin(b: &[u8]) -> String {
    b.iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>().trim().to_string()
}

struct Channel {
    name: String,
    unit: String,
    scale: f64,
    /// A trace of the pumps and ovens, not of a detector.
    inside: bool,
}

/// The names of the traces. The list tells how long its own head and records are.
fn channels(b: &[u8]) -> Vec<Channel> {
    let (Some(head), Some(size)) = (le(b, 0, 2), le(b, 4, 2).filter(|s| *s > 5)) else { return vec![] };
    b.get(head..).unwrap_or_default().chunks_exact(size).map(|r| {
        let text = &r[4..];
        let name = latin(text);
        let more = text.iter().position(|c| *c == 0).map_or(String::new(), |i| latin(&text[i + 1..]));
        let mut field = more.strip_prefix("$CC$,").unwrap_or("").split(',');
        let scale = field.next().and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0);
        let unit = field.nth(3).unwrap_or("").trim().to_string();
        // "(3) PDA Ch1" is channel 1 of the third module.
        let short = name.strip_prefix('(').and_then(|n| n.split_once(')')).filter(|n| n.0.bytes().all(|c| c.is_ascii_digit())).map_or(name.as_str(), |n| n.1.trim());
        let own = ["psi", "bar", "mbar", "kpa", "mpa", "%", "% power", "ul/min", "µl/min", "ml/min", "c", "°c", "degc"];
        Channel { inside: le(r, 0, 4) == Some(4) || own.contains(&unit.to_lowercase().as_str()), name: short.into(), unit, scale }
    }).collect()
}

/// Pairs of time and value behind a head that names its two columns.
fn points(b: &[u8]) -> Result<Signal, String> {
    let head = le(b, 0, 2).filter(|_| le(b, 4, 2) == Some(8) && le(b, 6, 2) == Some(2)).ok_or("it is not laid out as expected")?;
    let of = |c: &[u8]| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64;
    let (t, y): (Vec<f64>, Vec<Option<f64>>) = b.get(head..).unwrap_or_default().chunks_exact(8).map(|p| (of(p), Some(of(&p[4..])))).unzip();
    if t.len() < 30 {
        return Err("it has too few points for a trace".into());
    }
    trace(&t, &y, 1.0).map_err(|e| e.to_string())
}

/// The spectra of a diode array. Every pair is a wavelength and an absorbance in six bytes. The
/// absorbance counts in millionths, as the traces the same detector records beside it do.
fn spectra(idx: &[u8], dat: &[u8]) -> Result<Spectra, &'static str> {
    if idx.len() % SCAN != 0 || idx.len() < 2 * SCAN {
        return Err("their list of times is not laid out as expected");
    }
    let (mut times, mut values, mut grid) = (vec![], vec![], vec![]);
    for r in idx.chunks_exact(SCAN) {
        let (from, n) = (le(r, 0, 4).unwrap_or(0), le(r, 4, 4).unwrap_or(0) & 0x3F_FFFF);
        let scan = from.checked_add(6 * n).and_then(|to| dat.get(from..to)).ok_or("they are cut short")?;
        times.push(f32::from_le_bytes([r[12], r[13], r[14], r[15]]) as f64);
        for (j, pair) in scan.chunks_exact(6).enumerate() {
            let key = le(pair, 2, 4).unwrap_or(0);
            if times.len() == 1 {
                grid.push(key >> 4);
            } else if n != grid.len() || grid[j] != key >> 4 {
                return Err("their wavelengths change on the way, as they do in mass spectra");
            }
            let count = i16::from_le_bytes([pair[0], pair[1]]) as f64 * (1u64 << (2 * (key & 15))) as f64;
            values.push((count / 1000.0) as f32);
        }
        if n != grid.len() {
            return Err("their number of wavelengths changes on the way");
        }
    }
    let nms: Vec<f64> = grid.iter().map(|k| (k >> 5) as f64 * 2f64.powi((k & 31) as i32 - 23)).collect();
    let last = nms.len().saturating_sub(1);
    if last < 1 || nms.windows(2).any(|w| w[1] <= w[0]) || nms[0] < 100.0 || nms[last] > 2000.0 {
        return Err("their wavelengths make no sense");
    }
    if times.iter().any(|t| !t.is_finite()) || times.windows(2).any(|w| w[1] <= w[0]) {
        return Err("their times do not keep increasing");
    }
    let step_nm = (nms[last] - nms[0]) / last as f64;
    let even = nms.iter().enumerate().all(|(j, v)| (v - nms[0] - step_nm * j as f64).abs() < 0.01 * step_nm);
    // Wavelengths come as 210.0233459: more digits than the detector has.
    let short = |v: f64| (v * 100.0).round() / 100.0;
    let mut s = Spectra { units: "mAU".into(), start_nm: short(nms[0]), step_nm: if even { short(step_nm * 100.0) / 100.0 } else { step_nm }, wavelengths: nms.len(), values, nms: if even { vec![] } else { nms.iter().map(|v| short(*v)).collect() }, ..Spectra::default() };
    set_times(&mut s, times);
    Ok(s)
}

/// "03-Dec-2011" and "18:34:05" as the other readers give them.
fn moment(date: &str, time: &str) -> String {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let p: Vec<&str> = date.split('-').collect();
    match p[..] {
        [day, month, year] if year.len() == 4 => match MONTHS.iter().position(|m| month.eq_ignore_ascii_case(m)) {
            Some(m) => format!("{year}-{:02}-{day:0>2} {time}", m + 1),
            None => format!("{date} {time}"),
        },
        _ => format!("{date} {time}"),
    }.trim().to_string()
}

/// Reads run number `k` of those `runs` lists.
pub fn read(z: &Zip, k: usize) -> Result<Read, ReadError> {
    let home = runs(z).into_iter().nth(k).ok_or_else(|| ReadError::NotThisFormat("there is no such run in this archive".into()))?;
    let parts: Vec<&Part> = z.parts.iter().filter(|p| p.name.strip_prefix(home.as_str()).is_some_and(|n| !n.contains(['/', '\\']))).collect();
    let mut room = ROOM;
    let mut get = |name: &str| parts.iter().find(|p| p.base().eq_ignore_ascii_case(name)).map(|p| p.unpack(&mut room)).transpose();
    let text = get("_HEADER.TXT")?.unwrap_or_default().iter().map(|c| *c as char).collect::<String>();
    let say = |key: &str| text.lines().find_map(|l| l.strip_prefix("$$ ")?.strip_prefix(key)?.strip_prefix(':')).unwrap_or("").trim().to_string();
    let mut out = Read {
        format: "Waters MassLynx",
        sample: say("Acquired Name"),
        operator: say("User Name"),
        method: say("Inlet Method").rsplit(['\\', '/']).next().unwrap_or("").into(),
        acquired: moment(&say("Acquired Date"), &say("Acquired Time")),
        ..Read::default()
    };
    let list = channels(&get("_CHROMS.INF")?.unwrap_or_default());
    let (mut bad, mut own) = (vec![], vec![]);
    let there = |start: &str, end: &str, n: usize| parts.iter().any(|p| numbered(&p.name, start, end) == Some(n));
    for n in (1..=MOST).filter(|n| there("_CHRO", ".DAT", *n)) {
        let about = list.get(n - 1);
        let name = about.map(|c| c.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Channel {n}"));
        if about.is_some_and(|c| c.inside) {
            own.push(name);
            continue;
        }
        let read = get(&format!("_CHRO{n:03}.DAT")).map_err(|e| e.to_string()).and_then(|b| points(&b.unwrap_or_default()));
        let mut s = match read {
            Ok(s) => s,
            Err(why) => { bad.push(format!("{name} ({why})")); continue }
        };
        let (unit, scale) = about.map_or(("", 1.0), |c| (c.unit.as_str(), c.scale));
        if unit.eq_ignore_ascii_case("AU") {
            s.values.iter_mut().for_each(|v| *v *= 1000.0 / scale);
            s.units = "mAU".into();
        } else {
            s.units = if unit.is_empty() { "units".into() } else { unit.into() };
            if (scale - 1.0).abs() > 1e-4 {
                out.notes.push(format!("The file gives a scale of {scale:.0} for {name}, and nothing we have shows whether it was applied. The heights are as they stand in the file and may be {scale:.0} times too large. Amounts from a calibration are not affected."));
            }
        }
        out.signals.push(Signal { name, ..s });
    }
    // Absorbance is what most people come for.
    out.signals.sort_by_key(|s| s.units != "mAU");
    let functions = get("_FUNCTNS.INF")?;
    let size = |name: String| parts.iter().find(|p| p.base().eq_ignore_ascii_case(&name)).map_or(0, |p| p.size);
    let mut masses = functions.as_ref().is_some_and(|f| f.chunks_exact(FUNCTION).any(|r| r[0] as usize & 31 != DIODES));
    let mut more = 0;
    for n in (1..=MOST).filter(|n| there("_FUNC", ".IDX", *n)) {
        let (idx, dat) = (format!("_FUNC{n:03}.IDX"), format!("_FUNC{n:03}.DAT"));
        if !is_diodes(n, functions.as_deref(), size(idx.clone()), size(dat.clone())) {
            masses = true;
        } else if out.spectra.is_some() {
            more += 1;
        } else {
            let read = get(&idx).and_then(|i| Ok((i, get(&dat)?))).map_err(|_| "their file does not unpack").and_then(|(i, d)| spectra(&i.unwrap_or_default(), &d.ok_or("their file is missing")?));
            match read {
                Ok(s) => out.spectra = Some(s),
                // Without the list of functions these may have been masses all along.
                Err(_) if functions.is_none() => masses = true,
                Err(why) => bad.push(format!("the diode-array spectra ({why})")),
            }
        }
    }
    if out.signals.is_empty() && out.spectra.is_none() {
        let holds: Vec<String> = [masses.then_some("mass spectra"), (!own.is_empty()).then_some("traces of the instrument itself")].into_iter().flatten().map(String::from).collect();
        return Err(if !bad.is_empty() {
            super::none_read("nothing in this run can be read", &bad, "In MassLynx, export the chromatogram as AIA/ANDI (.cdf) or text and open that")
        } else if holds.is_empty() {
            ReadError::NotThisFormat("this run of Waters MassLynx holds no trace".into())
        } else {
            ReadError::NotThisFormat(format!("this run of Waters MassLynx holds {}, and no trace of another detector. In MassLynx, export the chromatogram you need as AIA/ANDI (.cdf) or text and open that", holds.join(" and ")))
        });
    }
    if !bad.is_empty() {
        out.notes.push(format!("Left out: {}.", listed(&bad)));
    }
    if masses {
        out.notes.push("The run also holds mass spectra, which are not shown.".into());
    }
    if more > 0 {
        out.notes.push(format!("The run holds the spectra of {} diode arrays. Only the first is shown.", more + 1));
    }
    if !own.is_empty() {
        out.notes.push(format!("The run also holds {}, which {} about the instrument and {} not shown.", listed(&own), if own.len() == 1 { "tells" } else { "tell" }, if own.len() == 1 { "is" } else { "are" }));
    }
    Ok(out)
}
