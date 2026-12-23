//! Agilent OpenLab `.dx` files: a zip archive with one `.CH` trace per detector signal inside.
use super::{chemstation::read_ch, listed, xml, zip::{Part, Zip}, Read, ReadError};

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
    if found.is_empty() {
        return Err(ReadError::NotThisFormat(if z.has(".uv") || z.has(".bin") { "this OpenLab file holds only spectra, and no single-wavelength trace".into() } else { "no detector trace inside this archive".into() }));
    }
    found.sort_by(|p, q| p.signal.name.cmp(&q.signal.name));
    let f = &found[0];
    let (sample, acquired, operator, method) = (f.sample.clone(), f.acquired.clone(), f.operator.clone(), f.method.clone());
    Ok(Read { format: "Agilent OpenLab", sample, acquired, operator, method, signals: found.into_iter().map(|f| f.signal).collect(), notes: unread(z, &mut room), ..Read::default() })
}

/// Says what else is in the file. A reader for one of these takes its line away.
fn unread(z: &Zip, room: &mut usize) -> Vec<String> {
    let mut out = vec![];
    if z.has(".uv") {
        out.push("The file also holds diode-array spectra, which are not shown.".to_string());
    }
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
