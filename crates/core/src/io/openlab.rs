//! Agilent OpenLab `.dx` files: a zip archive with one `.CH` trace per detector signal inside.
use super::{chemstation::{read_ch, ChFile}, ReadError};

/// The most one part may unpack to. Real traces are far smaller, a zip bomb is not.
const LIMIT: usize = 256 << 20;

pub(super) struct Part<'a> {
    pub name: String,
    packed: &'a [u8],
    deflated: bool,
}

fn number(b: &[u8], at: usize, len: usize) -> Option<usize> {
    b.get(at..at.checked_add(len)?).map(|s| s.iter().rev().fold(0, |n, v| n << 8 | *v as usize))
}

impl Part<'_> {
    pub fn unpack(&self) -> Result<Vec<u8>, ReadError> {
        if !self.deflated {
            return Ok(self.packed.to_vec());
        }
        miniz_oxide::inflate::decompress_to_vec_with_limit(self.packed, LIMIT).map_err(|_| ReadError::Damaged(format!("{} does not unpack", self.name)))
    }
}

/// The files in a zip archive, from the list at its end.
pub(super) fn parts(b: &[u8]) -> Option<Vec<Part<'_>>> {
    let end = (b.len().saturating_sub(65_557)..b.len().saturating_sub(21)).rev().find(|&i| b[i..].starts_with(b"PK\x05\x06"))?;
    let (count, mut at) = (number(b, end + 10, 2)?, number(b, end + 16, 4)?);
    let mut out = vec![];
    for _ in 0..count {
        if !b.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (method, size, name, extra, note, head) = (number(b, at + 10, 2)?, number(b, at + 20, 4)?, number(b, at + 28, 2)?, number(b, at + 30, 2)?, number(b, at + 32, 2)?, number(b, at + 42, 4)?);
        let from = head + 30 + number(b, head + 26, 2)? + number(b, head + 28, 2)?;
        out.push(Part { name: String::from_utf8_lossy(b.get(at + 46..at + 46 + name)?).into_owned(), packed: b.get(from..from.checked_add(size)?)?, deflated: method == 8 });
        at += 46 + name + extra + note;
    }
    Some(out)
}

pub fn read_dx(b: &[u8]) -> Result<Vec<ChFile>, ReadError> {
    let list = parts(b).ok_or_else(|| ReadError::Damaged("the archive is incomplete".into()))?;
    let has = |end: &str| list.iter().any(|p| p.name.to_lowercase().ends_with(end));
    if has("xl/workbook.xml") {
        return Err(ReadError::NotThisFormat("this is an Excel workbook. Save the sheet as CSV and open that".into()));
    }
    let mut found = list.iter().filter(|p| p.name.to_lowercase().ends_with(".ch")).map(|p| read_ch(&p.unpack()?)).collect::<Result<Vec<_>, _>>()?;
    if found.is_empty() {
        return Err(ReadError::NotThisFormat(if has(".uv") || has(".bin") { "this OpenLab file holds only spectra, and no single-wavelength trace".into() } else { "no detector trace inside this archive".into() }));
    }
    found.sort_by(|p, q| p.signal.name.cmp(&q.signal.name));
    Ok(found)
}
