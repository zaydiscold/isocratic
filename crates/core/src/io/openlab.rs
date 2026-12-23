//! Agilent OpenLab `.dx` files: a zip archive with one `.CH` trace per detector signal inside.
use super::{agilent_uv, chemstation::read_ch, listed, xml, zip::{Part, Zip}, Read, ReadError};

/// The most that all members of one file may unpack to.
const ROOM: usize = 512 << 20;

/// The runs in an OpenLab result (.sirslt, .rslt) that was packed as one archive.
pub fn runs<'z, 'a>(z: &'z Zip<'a>) -> Vec<&'z Part<'a>> {
    // A Mac adds a shadow of every file when it packs a folder.
    let mut list: Vec<_> = z.parts.iter().filter(|p| p.ends(".dx") && !p.base().starts_with("._")).collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

pub fn read_dx(z: &Zip) -> Result<Read, ReadError> {
    if z.has("xl/workbook.xml") {
        return Err(ReadError::NotThisFormat("this is an Excel workbook. Save the sheet as CSV and open that".into()));
    }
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
        (None, None) => return Err(ReadError::NotThisFormat(if z.has(".bin") { "this OpenLab file holds only mass spectra, and no single-wavelength trace".into() } else { "no detector trace inside this archive".into() })),
    };
    (run.format, run.signals, run.spectra, run.notes) = ("Agilent OpenLab", found.into_iter().map(|f| f.signal).collect(), spectra.and_then(|s| s.spectra), notes);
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
