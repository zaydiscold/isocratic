//! Chromeleon 7 archives (.cmbx): a zip with a list of injections and one member per signal.
use super::{le, listed, lzma, table::role, trace, xml, zip::Zip, Read, ReadError};
use crate::model::Signal;

/// The most that all signals of one injection may unpack to.
const ROOM: usize = 256 << 20;

pub fn is_archive(z: &Zip) -> bool {
    z.has("header.xml") && z.has(".cmd")
}

pub struct Injection {
    pub name: String,
    kind: String,
    /// Names and members.
    signals: Vec<(String, String)>,
}

/// The injections in the order of the sequence.
pub fn injections(z: &Zip) -> Result<Vec<Injection>, ReadError> {
    let list = z.parts.iter().find(|p| p.base().eq_ignore_ascii_case("header.xml")).ok_or_else(|| ReadError::Damaged("the list of injections is missing".into()))?;
    let x = xml::decode(&list.unpack(&mut (64 << 20))?);
    let (mut out, mut open, mut at): (Vec<Injection>, Vec<Option<usize>>, usize) = (vec![], vec![], 0);
    // Elements stand inside each other here: a sequence, its injections, their signals.
    while let Some(i) = x.get(at..).and_then(|r| r.find('<')).map(|i| at + i) {
        let Some(end) = tag_end(&x, i) else { break };
        let tag = &x[i..end];
        at = end;
        if tag.starts_with("</ChromeleonElement") {
            open.pop();
        } else if tag.starts_with("<ChromeleonElement ") {
            let get = |n| xml::attribute(tag, n).unwrap_or_default();
            let kind = get("ItemType");
            let mut inside = open.iter().rev().find_map(|o| *o);
            if kind.ends_with(".Injection") {
                out.push(Injection { name: get("Name"), kind: get("InjectionType"), signals: vec![] });
                inside = Some(out.len() - 1);
            } else if let Some(i) = inside.filter(|_| kind.ends_with(".Signal")) {
                out[i].signals.push((get("Name"), get("RawDataFilename")));
            }
            if !tag.ends_with("/>") {
                open.push(inside);
            }
        }
    }
    if out.iter().all(|i| i.signals.is_empty()) {
        return Err(ReadError::NotThisFormat("this Chromeleon archive holds no injection with a signal. When you send it to a file, include the raw data".into()));
    }
    Ok(out)
}

impl Injection {
    pub fn empty(&self) -> bool {
        self.signals.is_empty()
    }
}

/// Where a tag ends. A ">" inside quotes does not end it.
fn tag_end(x: &str, from: usize) -> Option<usize> {
    let mut quoted = false;
    x.as_bytes()[from..].iter().position(|c| {
        quoted ^= *c == b'"';
        *c == b'>' && !quoted
    }).map(|n| from + n + 1)
}

/// A whole number: six bits in the first byte, with its sign, then seven in each that follows.
fn whole(b: &[u8], at: &mut usize) -> Option<i128> {
    let mut next = || {
        *at += 1;
        b.get(*at - 1).copied()
    };
    let first = next()?;
    let (mut v, mut shift, mut more) = ((first & 63) as i128, 6, first & 128 != 0);
    while more {
        let c = next()?;
        if shift > 110 {
            return None;
        }
        v |= ((c & 127) as i128) << shift;
        shift += 7;
        more = c & 128 != 0;
    }
    Some(if first & 64 != 0 { -v } else { v })
}

fn double(b: &[u8], at: &mut usize) -> Option<f64> {
    let v = f64::from_le_bytes(b.get(*at..*at + 8)?.try_into().ok()?);
    *at += 8;
    Some(v).filter(|v| v.is_finite())
}

/// Times in minutes and values of one signal. `room` is how much may still be unpacked.
fn points(b: &[u8], room: &mut usize) -> Result<(Vec<f64>, Vec<Option<f64>>), &'static str> {
    let (mut t, mut y, mut at) = (vec![], vec![], 0);
    while at < b.len() {
        let len = le(b, at + 8, 8).filter(|n| *n >= 16).ok_or("it is cut short")?;
        let part = at.checked_add(len).and_then(|end| b.get(at + 16..end)).ok_or("it is cut short")?;
        let tag = b[at..at + 8].split(|c| *c == 0).next().unwrap_or(&[]);
        at += len;
        let done = match tag {
            b"SignHdr" => Some(()),
            b"PtsLDiff" => even(part, &mut t, &mut y),
            b"PtsLL2Df" => pairs(part, &mut t, &mut y),
            b"PtsDDCmp" => packed(part, &mut t, &mut y, room),
            _ => return Err("it is stored in a way this version does not know"),
        };
        done.ok_or("its points do not add up")?;
    }
    Ok((t, y))
}

/// Evenly spaced points: a start, a step and a scale, then differences.
fn even(b: &[u8], t: &mut Vec<f64>, y: &mut Vec<Option<f64>>) -> Option<()> {
    let mut at = 0;
    let start = double(b, &mut at)?;
    let mut next = || whole(b, &mut at);
    let (a, per, c, d) = (next()? as f64, next()? as f64, next()? as f64, next()? as f64);
    if !(a / per > 0.0) || d == 0.0 {
        return None;
    }
    let mut v = vec![];
    while at < b.len() {
        v.push(whole(b, &mut at)?);
    }
    // The last number closes the list.
    v.pop().filter(|n| *n == 0)?;
    let mut sum = 0i128;
    for (i, n) in v.iter().enumerate() {
        sum = sum.checked_add(*n)?;
        t.push(start + i as f64 * a / per);
        y.push(Some(sum as f64 * c / d));
    }
    Some(())
}

/// Points at any time: changes of the slope, of time and value in turn.
fn pairs(b: &[u8], t: &mut Vec<f64>, y: &mut Vec<Option<f64>>) -> Option<()> {
    let mut at = 0;
    let (per_minute, per_unit) = (double(b, &mut at)?, double(b, &mut at)?);
    if !(per_minute > 0.0) || per_unit == 0.0 {
        return None;
    }
    let mut v = vec![];
    while at < b.len() {
        v.push(whole(b, &mut at)?);
    }
    v.pop().filter(|n| *n == 0)?;
    if v.len() % 2 != 0 {
        return None;
    }
    let (mut level, mut slope) = ([0i128; 2], [0i128; 2]);
    for (i, p) in v.chunks_exact(2).enumerate() {
        for k in 0..2 {
            if i > 0 {
                slope[k] = slope[k].checked_add(p[k])?;
            }
            level[k] = if i == 0 { p[k] } else { level[k].checked_add(slope[k])? };
        }
        t.push(level[0] as f64 / per_minute);
        y.push(Some(level[1] as f64 / per_unit));
    }
    Some(())
}

/// Plain pairs of 64-bit numbers, packed.
fn packed(b: &[u8], t: &mut Vec<f64>, y: &mut Vec<Option<f64>>, room: &mut usize) -> Option<()> {
    let mut at = 0;
    let (one, zero, plain, size) = (whole(b, &mut at)?, whole(b, &mut at)?, usize::try_from(whole(b, &mut at)?).ok()?, usize::try_from(whole(b, &mut at)?).ok()?);
    // One byte about the dictionary stands before the packed bytes.
    let body = b.get(at + 1..).filter(|p| p.len() == size || p.len() + 1 == size)?;
    if (one, zero) != (1, 0) || plain % 16 != 0 {
        return None;
    }
    *room = room.checked_sub(plain)?;
    let raw = lzma::unpack(body, plain)?;
    let mut at = 0;
    while at < raw.len() {
        t.push(double(&raw, &mut at)?);
        y.push(Some(double(&raw, &mut at)?));
    }
    Some(())
}

pub fn read(z: &Zip, inj: &Injection) -> Result<Read, ReadError> {
    let mut out = Read { format: "Chromeleon archive", sample: inj.name.clone(), ..Read::default() };
    out.hints.role = role(&inj.kind);
    let (mut bad, mut short, mut room) = (vec![], vec![], ROOM);
    for (name, file) in &inj.signals {
        let made = z.parts.iter().find(|p| p.base() == file).ok_or_else(|| "it is not in the file".to_string())
            .and_then(|p| p.unpack(&mut room).map_err(|_| "it is damaged".to_string()))
            .and_then(|b| points(&b, &mut room).map_err(String::from))
            .and_then(|(t, y)| if t.len() < 30 { Ok(None) } else { trace(&t, &y, 1.0).map(Some).map_err(|_| "its times do not keep increasing".into()) });
        match made {
            Ok(Some(s)) => out.signals.push(Signal { name: name.clone(), units: "units".into(), ..s }),
            Ok(None) => short.push(name.clone()),
            Err(why) => bad.push(format!("{name} ({why})")),
        }
    }
    if out.signals.is_empty() {
        return Err(if bad.is_empty() { ReadError::NotThisFormat(format!("\"{}\" holds no signal that can be shown. In Chromeleon, export it as text or as AIA and open that", inj.name)) } else { super::none_read(&format!("no signal of \"{}\" can be read", inj.name), &bad, "In Chromeleon, export it as text or as AIA and open that") });
    }
    // Pumps and ovens are listed among the detectors.
    let beside = |s: &Signal| ["press", "temp", "flow", "_total", "current", "%"].iter().any(|w| s.name.to_lowercase().contains(w));
    out.signals.sort_by_key(beside);
    if !bad.is_empty() {
        out.notes.push(format!("Left out: {}.", listed(&bad)));
    }
    if !short.is_empty() {
        out.notes.push(format!("Too short to be a trace and left out: {}.", listed(&short)));
    }
    out.notes.push("The units of the signals are not read from a Chromeleon archive, so heights and areas are given in plain units.".into());
    Ok(out)
}
