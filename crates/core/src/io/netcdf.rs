//! AIA/ANDI chromatography files (ASTM E1947), the vendor-neutral export.
//! These are classic netCDF files, versions 1 and 2.
use super::ReadError;
use crate::model::Signal;
use std::collections::HashMap;

pub struct Andi {
    pub text: HashMap<String, String>,
    pub signal: Signal,
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

fn cut() -> ReadError {
    ReadError::Damaged("the file ends too early".into())
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ReadError> {
        let s = self.at.checked_add(n).and_then(|e| self.b.get(self.at..e)).ok_or_else(cut)?;
        self.at += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<usize, ReadError> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().map_err(|_| cut())?) as usize)
    }
    fn name(&mut self) -> Result<String, ReadError> {
        let n = self.u32()?;
        let s = String::from_utf8_lossy(self.take(n)?).into_owned();
        self.take((4 - n % 4) % 4)?;
        Ok(s)
    }
    /// A list starts with a tag and a count. Both are zero when it is empty.
    fn list(&mut self, tag: usize) -> Result<usize, ReadError> {
        let (t, n) = (self.u32()?, self.u32()?);
        match (t, n) {
            (0, 0) => Ok(0),
            (t, n) if t == tag && n <= self.b.len() / 4 => Ok(n),
            _ => Err(ReadError::Damaged("the header does not make sense".into())),
        }
    }
    fn attributes(&mut self) -> Result<HashMap<String, String>, ReadError> {
        let mut out = HashMap::new();
        for _ in 0..self.list(12)? {
            let name = self.name()?;
            let (kind, n) = (self.u32()?, self.u32()?);
            let len = size(kind)?.checked_mul(n).ok_or_else(cut)?;
            let raw = self.take(len)?;
            self.take((4 - len % 4) % 4)?;
            let value = if kind == 2 {
                String::from_utf8_lossy(raw).trim_end_matches('\0').trim().to_string()
            } else {
                numbers(raw, kind).first().map(f64::to_string).unwrap_or_default()
            };
            out.insert(name, value);
        }
        Ok(out)
    }
}

fn size(kind: usize) -> Result<usize, ReadError> {
    match kind {
        1 | 2 => Ok(1),
        3 => Ok(2),
        4 | 5 => Ok(4),
        6 => Ok(8),
        _ => Err(ReadError::Damaged(format!("unknown value type {kind}"))),
    }
}

fn numbers(raw: &[u8], kind: usize) -> Vec<f64> {
    match kind {
        1 => raw.iter().map(|b| *b as i8 as f64).collect(),
        3 => raw.chunks_exact(2).map(|c| i16::from_be_bytes([c[0], c[1]]) as f64).collect(),
        4 => raw.chunks_exact(4).map(|c| i32::from_be_bytes([c[0], c[1], c[2], c[3]]) as f64).collect(),
        5 => raw.chunks_exact(4).map(|c| f32::from_be_bytes([c[0], c[1], c[2], c[3]]) as f64).collect(),
        6 => raw.chunks_exact(8).map(|c| f64::from_be_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])).collect(),
        _ => vec![],
    }
}

pub fn read_cdf(b: &[u8]) -> Result<Andi, ReadError> {
    let wide = match b.get(..4) {
        Some(b"CDF\x01") => false,
        Some(b"CDF\x02") => true,
        Some(b"\x89HDF") => return Err(ReadError::NotThisFormat("netCDF-4 file. Export it as classic AIA/ANDI".into())),
        _ => return Err(ReadError::NotThisFormat("expected a classic netCDF file".into())),
    };
    let mut c = Cursor { b, at: 4 };
    c.u32()?;
    let mut dims = vec![];
    for _ in 0..c.list(10)? {
        c.name()?;
        dims.push(c.u32()?);
    }
    let text = c.attributes()?;
    let mut vars: HashMap<String, (Vec<f64>, HashMap<String, String>)> = HashMap::new();
    for _ in 0..c.list(11)? {
        let name = c.name()?;
        let rank = c.u32()?;
        let mut count = 1usize;
        for _ in 0..rank {
            let d = *dims.get(c.u32()?).ok_or_else(cut)?;
            count = count.checked_mul(d).ok_or_else(cut)?;
        }
        let attrs = c.attributes()?;
        let kind = c.u32()?;
        c.u32()?;
        let high = if wide { c.u32()? } else { 0 };
        let begin = (high << 32) | c.u32()?;
        if kind != 2 {
            let len = count.checked_mul(size(kind)?).ok_or_else(cut)?;
            let raw = begin.checked_add(len).and_then(|e| b.get(begin..e)).ok_or_else(cut)?;
            vars.insert(name, (numbers(raw, kind), attrs));
        }
    }
    let (values, attrs) = vars.remove("ordinate_values").ok_or_else(|| ReadError::NotThisFormat("no chromatogram inside".into()))?;
    let one = |n: &str| vars.get(n).and_then(|v| v.0.first()).copied().filter(|v| v.is_finite());
    // The standard says seconds. Some exporters write minutes and say so.
    let minutes = text.get("retention_unit").is_some_and(|u| u.to_lowercase().starts_with("min"));
    let per = if minutes { 1.0 } else { 60.0 };
    let step = one("actual_sampling_interval").filter(|s| *s > 0.0).ok_or_else(|| ReadError::Damaged("no sampling interval".into()))?;
    if values.len() < 2 || values.iter().any(|v| !v.is_finite()) {
        return Err(ReadError::Damaged("the trace is empty or holds values that are not numbers".into()));
    }
    let scale = attrs.get("scale_factor").and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let offset = attrs.get("add_offset").and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let pick = |n: &str| text.get(n).filter(|s| !s.is_empty()).cloned();
    Ok(Andi {
        signal: Signal {
            name: pick("detector_name").or_else(|| pick("detection_method_name")).unwrap_or_else(|| "Detector".into()),
            units: pick("detector_unit").unwrap_or_else(|| "units".into()),
            start_min: one("actual_delay_time").unwrap_or(0.0) / per,
            step_min: step / per,
            values: values.iter().map(|v| v * scale + offset).collect(),
        },
        text,
    })
}
