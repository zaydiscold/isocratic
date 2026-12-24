//! Agilent diode-array spectra: `.uv` files from ChemStation (layouts 31 and 131), and the same
//! layout inside an OpenLab `.dx`, where every number is stored whole and has two scale factors.
use super::{chemstation::{bytes, text}, chemstation_report::{decode, inside}, zip::Zip, Read, ReadError};
use crate::model::Spectra;

/// The layout number, when this is a file of spectra we can read.
pub fn version(b: &[u8]) -> Option<u32> {
    [(&b"\x0231"[..], 31), (&b"\x03131"[..], 131)].iter().find(|(start, _)| b.starts_with(start)).map(|x| x.1)
}

/// Reads one `.uv` file. `scale` is what the archive around it says to multiply by, 1 when the file
/// stands alone.
pub fn read_uv(b: &[u8], scale: f64) -> Result<Read, ReadError> {
    let wide = version(b).ok_or_else(|| ReadError::NotThisFormat("expected Agilent spectra, version 31 or 131".into()))? == 131;
    let damaged = |m: &str| ReadError::Damaged(m.into());
    let block = u32::from_be_bytes(bytes(b, 0x108)?) as usize;
    let end = u32::from_be_bytes(bytes(b, 0x104)?) as usize;
    let count = u32::from_be_bytes(bytes(b, 0x116)?) as usize;
    let mut at = block.checked_sub(1).and_then(|n| n.checked_mul(512)).ok_or_else(|| damaged("impossible data block"))?;
    let own = f64::from_be_bytes(bytes(b, if wide { 0xC0D } else { 0x13E })?);
    let scale = own * scale;
    if !scale.is_finite() || scale == 0.0 {
        return Err(damaged("unusable scale factor"));
    }
    // The end and the number of spectra are written when a run finishes. A run that was broken off
    // has neither, but what it recorded until then is there.
    let open = end == 0 && count == 0;
    let (end, count) = if open { (b.len(), usize::MAX) } else { (end, count) };
    if end > b.len() || at > end {
        return Err(damaged("the end of the file is missing"));
    }
    let (mut times, mut values, mut grid) = (vec![], vec![], None);
    let word = |at: usize| bytes(b, at).map(u16::from_le_bytes);
    for _ in 0..count {
        // Whatever stands after the last whole spectrum was still being written.
        if open && !(word(at + 2).is_ok_and(|s| s >= 22 && at + s as usize <= end) && word(at).is_ok_and(|k| k == 67 || k == 70)) {
            break;
        }
        let (kind, size) = (word(at)?, word(at + 2)? as usize);
        let time = u32::from_le_bytes(bytes(b, at + 4)?) as f64 / 60_000.0;
        let now = (word(at + 8)?, word(at + 10)?, word(at + 12)?);
        let next = at + size;
        if now.2 == 0 || now.1 < now.0 || next > end || size < 22 {
            return Err(ReadError::Damaged(format!("the spectrum at byte {at} makes no sense")));
        }
        if *grid.get_or_insert(now) != now {
            return Err(ReadError::NotThisFormat(format!("the wavelengths of these spectra change at {time:.3} min, which this version does not read. Export the run as AIA/ANDI (.cdf) or CSV")));
        }
        if times.last().is_some_and(|t| time <= *t) {
            return Err(damaged("the times do not keep increasing"));
        }
        let (many, mut p, mut level) = (((now.1 - now.0) / now.2) as usize + 1, at + 22, 0i64);
        for _ in 0..many {
            // Nothing is read beyond this record, whatever the header claims.
            let stored = match kind {
                67 => {
                    let step = i16::from_le_bytes(bytes(b, p)?);
                    p += 2;
                    if step == i16::MIN {
                        level = i32::from_le_bytes(bytes(b, p)?) as i64;
                        p += 4;
                    } else {
                        level += step as i64;
                    }
                    level as f64
                }
                70 => {
                    p += 8;
                    f64::from_le_bytes(bytes(b, p - 8)?)
                }
                _ => return Err(ReadError::NotThisFormat(format!("these spectra are of a kind this version does not read ({kind}, at byte {at}). Export the run as AIA/ANDI (.cdf) or CSV"))),
            };
            let v = (stored * scale) as f32;
            if p > next || !v.is_finite() {
                return Err(ReadError::Damaged(format!("the spectrum at byte {at} is cut short or holds values that are not numbers")));
            }
            values.push(v);
        }
        if p != next {
            return Err(ReadError::Damaged(format!("the spectrum at byte {at} is longer than its wavelengths")));
        }
        times.push(time);
        at = next;
    }
    let Some((first, last, step)) = grid.filter(|g| times.len() > 1 && g.1 > g.0) else { return Err(ReadError::NotThisFormat(format!("this file holds {} spectra, and a run needs at least two", times.len()))) };
    if at != end && !open {
        return Err(damaged("the spectra do not end where the file says"));
    }
    let say = |new: usize, old: usize| text(b, if wide { new } else { old }, wide).unwrap_or_default();
    let units = say(0xC15, 0x146);
    let mut spectra = Spectra { units: if units.is_empty() { "mAU".into() } else { units }, start_nm: first as f64 / 20.0, step_nm: step as f64 / 20.0, wavelengths: ((last - first) / step) as usize + 1, values, ..Spectra::default() };
    let notes = if open { vec![format!("This run was never finished, so its file does not say how much it holds. All {} spectra that were recorded are here.", times.len())] } else { vec![] };
    set_times(&mut spectra, times);
    Ok(Read { notes, format: "Agilent ChemStation", sample: say(0x35A, 0x18), operator: say(0x758, 0x94), acquired: say(0x957, 0xB2), method: say(0xA0E, 0xE4), spectra: Some(spectra), ..Read::default() })
}

/// Settles the times of the rows. A detector may change its pace on the way, and then every row keeps
/// its own time.
pub fn set_times(s: &mut Spectra, times: Vec<f64>) {
    s.times = times.len();
    s.start_min = times.first().copied().unwrap_or(0.0);
    s.step_min = (times.last().copied().unwrap_or(0.0) - s.start_min) / (times.len().max(2) - 1) as f64;
    // Text files round their times, which is no change of pace.
    let even = times.iter().enumerate().all(|(i, t)| (t - s.start_min - s.step_min * i as f64).abs() <= 0.05 * s.step_min);
    s.at = if even { vec![] } else { times };
}

/// The spectra inside an OpenLab archive, if it holds any.
pub fn in_archive(z: &Zip, room: &mut usize) -> Result<Option<Read>, ReadError> {
    let Some(part) = z.parts.iter().find(|p| p.ends(".uv")) else { return Ok(None) };
    let about = z.parts.iter().find(|p| p.name.eq_ignore_ascii_case("injection.acmd")).map(|p| p.unpack(room)).transpose()?.unwrap_or_default();
    let (about, id) = (decode(&about), part.base().split('.').next().unwrap_or("").to_lowercase());
    // Without the archive's own factor the numbers come out some 2,000 times too large.
    let entry = about.split("<Signal>").skip(1).find(|s| inside(s, "TraceId").is_some_and(|t| t.eq_ignore_ascii_case(&id)));
    let scale = entry.and_then(|s| inside(s, "ScaleFactor")).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v != 0.0)
        .ok_or_else(|| ReadError::NotThisFormat("the archive does not say how its spectra are scaled".into()))?;
    let mut f = read_uv(&part.unpack(room)?, scale)?;
    if let (Some(u), Some(s)) = (entry.and_then(|s| inside(s, "Units")).filter(|u| !u.is_empty()), &mut f.spectra) {
        s.units = u.into();
    }
    Ok(Some(f))
}
