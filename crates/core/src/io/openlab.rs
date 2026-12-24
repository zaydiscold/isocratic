//! Agilent OpenLab `.dx` files: a zip archive with one `.CH` trace per detector signal inside.
use super::{agilent_uv, chemstation::read_ch, listed, xml, zip::{Part, Zip}, Read, ReadError};

/// The most that all members of one file may unpack to.
const ROOM: usize = 512 << 20;

/// The runs in an OpenLab result (.sirslt, .rslt) that was packed as one archive.
pub fn runs<'z, 'a>(z: &'z Zip<'a>) -> Vec<&'z Part<'a>> {
    let mut list: Vec<_> = z.parts.iter().filter(|p| p.ends(".dx")).collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

/// The run folders (.D) in an archive that holds several. Their traces belong to different samples.
pub fn folders(z: &Zip) -> Vec<String> {
    let mut list: Vec<String> = z.parts.iter().filter(|p| p.ends(".ch") || p.ends(".uv")).map(|p| {
        let lower = p.name.to_ascii_lowercase();
        let end = lower.find(".d/").or_else(|| lower.find(".d\\")).map_or(p.name.len() - p.base().len(), |i| i + 3);
        p.name[..end].to_string()
    }).collect();
    list.sort();
    list.dedup();
    list
}

/// One of these folders, as an archive of its own.
pub fn folder<'a>(z: &Zip<'a>, name: &str) -> Zip<'a> {
    Zip { parts: z.parts.iter().filter(|p| p.name.starts_with(name)).cloned().collect() }
}

/// What to say about an archive without a trace: what else it is, and what to do with it.
fn nothing(z: &Zip) -> String {
    if z.has("injection.acmd") || z.has(".acaml") {
        return if z.has(".bin") { "this OpenLab file holds only mass spectra, and no single-wavelength trace" } else { "no detector trace inside this archive" }.into();
    }
    // An Agilent run folder with a mass spectrometer and no other detector.
    if z.has("data.ms") {
        return "this Agilent run holds only mass spectra, and no trace of another detector. In the Agilent software, export it as AIA/ANDI (.cdf) and open that".into();
    }
    const RUNS: [&str; 16] = [".cdf", ".dx", ".lcd", ".gcd", ".cmbx", ".csv", ".txt", ".tsv", ".asc", ".arw", ".xlsx", ".xlsm", ".prm", ".mzml", ".zip", ".raw"];
    match z.parts.iter().filter(|p| RUNS.iter().any(|e| p.ends(e))).count() {
        0 => {
            let names: Vec<String> = z.parts.iter().filter(|p| !p.base().is_empty() && !p.base().starts_with('.')).map(|p| p.base().to_string()).collect();
            if names.is_empty() { "this archive is empty".into() } else { format!("there is no run in this archive that Isocratic can read. It holds {}. Export the run from the instrument software as AIA/ANDI (.cdf) or text and open that", listed(&names)) }
        }
        1 => "this is a packed folder. Unpack it and open the file inside".into(),
        n => format!("this is a packed folder with {n} files that may be runs. Unpack it and open the folder"),
    }
}

pub fn read_dx(z: &Zip) -> Result<Read, ReadError> {
    let mut room = ROOM;
    let mut found = z.parts.iter().filter(|p| p.ends(".ch")).map(|p| read_ch(&p.unpack(&mut room)?)).collect::<Result<Vec<_>, _>>()?;
    found.sort_by(|p, q| p.signal.name.cmp(&q.signal.name));
    let mut notes = vec![];
    let spectra = match agilent_uv::in_archive(z, &mut room) {
        // Traces beside damaged spectra are still worth having, as long as it says what is missing.
        Err(e) if !found.is_empty() => {
            notes.push(format!("The spectra in this file could not be read: {e}"));
            None
        }
        r => r?,
    };
    notes.extend(unread(z, &mut room));
    let mut run = match (found.first(), &spectra) {
        (Some(f), _) => Read { sample: f.sample.clone(), acquired: f.acquired.clone(), operator: f.operator.clone(), method: f.method.clone(), ..Read::default() },
        (None, Some(s)) => Read { sample: s.sample.clone(), acquired: s.acquired.clone(), operator: s.operator.clone(), method: s.method.clone(), ..Read::default() },
        (None, None) => return Err(ReadError::NotThisFormat(nothing(z))),
    };
    let folder = z.parts.iter().any(|p| p.name.to_ascii_lowercase().contains(".d/"));
    (run.format, run.signals, run.spectra, run.notes) = (if folder { "Agilent ChemStation" } else { "Agilent OpenLab" }, found.into_iter().map(|f| f.signal).collect(), spectra.and_then(|s| s.spectra), notes);
    Ok(run)
}

/// Says what else is in the file. A reader for one of these takes its line away.
fn unread(z: &Zip, room: &mut usize) -> Vec<String> {
    let mut out = vec![];
    if z.parts.iter().any(|p| [".ms", ".bin", ".tic"].iter().any(|e| p.ends(e))) {
        out.push("The file also holds mass spectra, which are not shown.".into());
    }
    let status = z.parts.iter().filter(|p| p.ends(".it")).count();
    if status > 0 {
        out.push(format!("The file also holds {status} {}, such as pressure and temperature, which {} not shown.", if status == 1 { "trace of the instrument itself" } else { "traces of the instrument itself" }, if status == 1 { "is" } else { "are" }));
    }
    // The list of signals can name some whose points were never stored.
    let list = z.parts.iter().find(|p| p.ends("injection.acmd")).and_then(|p| p.unpack(room).ok()).map(|b| xml::decode(&b)).unwrap_or_default();
    let gone: Vec<String> = xml::each(&list, "Signal").filter_map(|s| {
        let id = xml::text(s, "TraceId")?.to_lowercase();
        let there = z.parts.iter().any(|p| p.base().to_lowercase().strip_prefix(&id).is_some_and(|r| r.starts_with('.')));
        (!there).then(|| xml::text(s, "Description").unwrap_or(id))
    }).collect();
    if !gone.is_empty() {
        out.push(format!("Named in the file, but without any points: {}.", listed(&gone)));
    }
    out
}
