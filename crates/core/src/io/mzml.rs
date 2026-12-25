//! mzML, the open format of mass spectrometry. Only its chromatograms are read: the trace of a UV
//! detector, the total ion current, single ions and transitions. The spectra are not.
use super::{listed, none_read, trace, xml, Read, ReadError};
use crate::model::Signal;
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

/// The most that all traces of one file may unpack to.
const ROOM: usize = 512 << 20;
const INSTEAD: &str = "Convert the run again with msconvert, or export the chromatogram as AIA/ANDI (.cdf) or as text, time and signal";

pub fn is(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&b[..b.len().min(2000)]);
    head.contains("<mzML") || head.contains("<indexedmzML")
}

/// The parameter with this number in the public list of terms (psi-ms.obo).
fn term<'a>(e: &'a str, number: &str) -> Option<&'a str> {
    xml::each(e, "cvParam").find(|p| xml::attribute(p, "accession").as_deref() == Some(number))
}
fn has(e: &str, number: &str) -> bool {
    term(e, number).is_some()
}

/// What is said about an element: its own parameters and those of the groups it points to.
fn about(e: &str, groups: &[(String, &str)]) -> String {
    let mut out = e.to_string();
    for r in xml::each(e, "referenceableParamGroupRef").filter_map(|r| xml::attribute(r, "ref")) {
        out.extend(groups.iter().filter(|g| g.0 == r).map(|g| g.1));
    }
    out
}

/// How many of this unit make a minute. Some programs give only its name.
fn per_minute(p: &str) -> Option<f64> {
    match xml::attribute(p, "unitAccession").or_else(|| xml::attribute(p, "unitName"))?.as_str() {
        "UO:0000031" | "MS:1000038" | "minute" => Some(1.0),
        "UO:0000010" | "MS:1000039" | "second" => Some(60.0),
        "UO:0000028" | "millisecond" => Some(60_000.0),
        "UO:0000032" | "hour" => Some(1.0 / 60.0),
        _ => None,
    }
}

fn base64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut held, mut bits) = (Vec::with_capacity(s.len() / 4 * 3), 0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        (held, bits) = (held << 6 | v as u32, bits + 6);
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Some(out)
}

/// MS-Numpress, three ways to write numbers in few bytes (Teleman and others, Mol. Cell. Proteomics 2014, 13, 1537).
#[derive(Clone, Copy)]
enum Press { Line, Whole, Log }

/// Whole numbers in half bytes: first how many leading zeros or ones were left out, then the rest, lowest first.
struct Halves<'a> { b: &'a [u8], at: usize }
impl Halves<'_> {
    fn half(&mut self) -> Option<u32> {
        let c = *self.b.get(self.at / 2)?;
        self.at += 1;
        Some(if self.at % 2 == 1 { c >> 4 } else { c & 15 } as u32)
    }
    fn next(&mut self) -> Option<u32> {
        let head = self.half()?;
        let (out, mut v) = if head <= 8 { (head, 0) } else { (head - 8, !(u32::MAX >> (4 * (head - 8)))) };
        for i in 0..8 - out {
            v |= self.half()? << (4 * i);
        }
        Some(v)
    }
    /// Whether everything was used. Half a byte can be left over.
    fn done(&self) -> bool {
        self.at.div_ceil(2) == self.b.len()
    }
}

/// Exactly this many numbers. Nothing when there are fewer or more of them.
fn pressed(b: &[u8], how: Press, count: usize) -> Option<Vec<f64>> {
    if count == 0 {
        return b.is_empty().then(Vec::new);
    }
    // No number takes less than half a byte.
    if count > b.len().checked_mul(2)? {
        return None;
    }
    if let Press::Whole = how {
        let mut h = Halves { b, at: 0 };
        let out = (0..count).map(|_| h.next().map(f64::from)).collect();
        return if h.done() { out } else { None };
    }
    let scale = f64::from_be_bytes(b.get(..8)?.try_into().ok()?);
    if !(scale.is_finite() && scale > 0.0) {
        return None;
    }
    let b = &b[8..];
    if let Press::Log = how {
        if b.len() != count.checked_mul(2)? {
            return None;
        }
        return (0..count).map(|i| Some((u16::from_le_bytes(b.get(2 * i..2 * i + 2)?.try_into().ok()?) as f64 / scale).exp() - 1.0)).collect();
    }
    // Each time is written as what a straight line through the two before it misses.
    let first = |i: usize| Some(u32::from_le_bytes(b.get(4 * i..4 * i + 4)?.try_into().ok()?) as i64);
    let (mut out, mut before) = (vec![first(0)? as f64 / scale], first(0)?);
    if count > 1 {
        let (mut last, mut h) = (first(1)?, Halves { b: &b[8..], at: 0 });
        out.push(last as f64 / scale);
        for _ in 2..count {
            let y = last.wrapping_mul(2).wrapping_sub(before).wrapping_add(h.next()? as i32 as i64);
            (before, last) = (last, y);
            out.push(y as f64 / scale);
        }
        if !h.done() {
            return None;
        }
    } else if b.len() != 4 {
        return None;
    }
    Some(out)
}

/// The numbers of one array.
fn numbers(e: &str, say: &str, count: usize, room: &mut usize) -> Result<Vec<f64>, String> {
    let ways = [("MS:1002312", "MS:1002746", Press::Line), ("MS:1002313", "MS:1002747", Press::Whole), ("MS:1002314", "MS:1002748", Press::Log)];
    if let Some((_, zipped, how)) = ways.iter().find(|w| has(say, w.0) || has(say, w.1)) {
        let raw = base64(xml::each(e, "binary").next().map_or("", xml::inner)).ok_or("holds text that is not numbers")?;
        let size = count.checked_mul(8).filter(|n| n <= room).ok_or("is larger than any trace")?;
        // Half a byte and eight more at the most for each number, and two numbers in front.
        let raw = if has(say, zipped) || has(say, "MS:1000574") { decompress_to_vec_zlib_with_limit(&raw, size + 16).map_err(|_| "does not unpack")? } else { raw };
        let out = pressed(&raw, *how, count).ok_or("does not hold as many numbers as it says")?;
        *room -= size;
        return Ok(out);
    }
    let wide = if has(say, "MS:1000523") || has(say, "MS:1000522") { 8 } else if has(say, "MS:1000521") || has(say, "MS:1000519") { 4 } else { return Err("does not say how its numbers are written".into()) };
    let whole = has(say, "MS:1000522") || has(say, "MS:1000519");
    let raw = base64(xml::each(e, "binary").next().map_or("", xml::inner)).ok_or("holds text that is not numbers")?;
    let raw = if has(say, "MS:1000574") && !raw.is_empty() {
        let most = count.checked_mul(wide).filter(|n| n <= room).ok_or("is larger than any trace")?;
        decompress_to_vec_zlib_with_limit(&raw, most).map_err(|_| "does not unpack")?
    } else if has(say, "MS:1000576") || raw.is_empty() {
        raw
    } else {
        return Err("is compressed in a way this version does not read".into());
    };
    if raw.len() != count.saturating_mul(wide) || raw.len() > *room {
        return Err("is cut short".into());
    }
    *room -= raw.len();
    Ok(raw.chunks_exact(wide).map(|c| match (c.try_into(), whole) {
        (Ok(a), false) => f64::from_le_bytes(a),
        (Ok(a), true) => i64::from_le_bytes(a) as f64,
        _ => { let a = [c[0], c[1], c[2], c[3]]; if whole { i32::from_le_bytes(a) as f64 } else { f32::from_le_bytes(a) as f64 } }
    }).collect())
}

/// Where a trace belongs in the list: detectors first, then all ions, then single ones.
fn rank(e: &str) -> u8 {
    let any = |l: &[&str]| l.iter().any(|a| has(e, a));
    if any(&["MS:1000812", "MS:1000813"]) { 0 } else if has(e, "MS:1000235") { 2 } else if has(e, "MS:1000628") { 3 } else if any(&["MS:1000627", "MS:1001472", "MS:1001473"]) { 4 } else { 1 }
}

/// The part of a long name that says something.
fn short(id: &str) -> String {
    let told = id.split_once(" name=").map(|n| format!("{} ", n.1)).unwrap_or_default();
    let end = [" start=", " sample=", " function="].iter().filter_map(|w| id.find(w)).min().unwrap_or(id.len());
    format!("{told}{}", &id[..end])
}

/// One trace, and whether its points had to be moved to even steps.
fn one(e: &str, groups: &[(String, &str)], room: &mut usize) -> Result<(Signal, bool), String> {
    let count = |e: &str, name: &str| xml::attribute(e, name).and_then(|n| n.parse::<usize>().ok());
    let usual = count(e, "defaultArrayLength").unwrap_or(0);
    let (mut time, mut level) = (None, None);
    for a in xml::each(e, "binaryDataArray") {
        let say = about(&a[..a.find("<binary>").unwrap_or(a.len())], groups);
        let n = count(a, "arrayLength").unwrap_or(usual);
        if let Some(p) = term(&say, "MS:1000595") {
            let per = per_minute(p).ok_or("does not say whether its times are minutes or seconds")?;
            time = Some((numbers(a, &say, n, room)?, per));
        } else if let Some(p) = term(&say, "MS:1000515") {
            level = Some((numbers(a, &say, n, room)?, xml::attribute(p, "unitName").unwrap_or_default()));
        }
    }
    let ((t, per), (y, unit)) = time.zip(level).ok_or("has no times or no signal")?;
    let units = match unit.as_str() { "" => "units", "number of detector counts" | "number of counts" => "counts", "absorbance unit" => "AU", u => u }.to_string();
    let s = trace(&t, &y.iter().map(|v| Some(*v)).collect::<Vec<_>>(), per).map_err(|e| e.to_string().split(". ").next().unwrap_or("").replace("this file has", "has"))?;
    let moved = s.gaps.is_empty() && s.values != y;
    Ok((Signal { units, ..s }, moved))
}

/// The total ion current put together from the spectra, for a file that lists no chromatogram.
fn total(x: &str, groups: &[(String, &str)]) -> Option<Signal> {
    let (mut t, mut y) = (vec![], vec![]);
    for e in xml::each(x, "spectrum") {
        let say = about(&e[..e.find("<binaryDataArrayList").unwrap_or(e.len())], groups);
        let value = |p: &str| xml::attribute(p, "value")?.parse::<f64>().ok();
        if term(&say, "MS:1000511").and_then(value).is_some_and(|l| l > 1.0) || has(&say, "MS:1000580") {
            continue;
        }
        let at = term(&say, "MS:1000016")?;
        t.push(value(at)? / per_minute(at)?);
        y.push(Some(term(&say, "MS:1000285").and_then(value)?));
    }
    trace(&t, &y, 1.0).ok().map(|s| Signal { name: "TIC".into(), units: "counts".into(), ..s })
}

pub fn read(b: &[u8]) -> Result<Read, ReadError> {
    let x = xml::decode(b);
    if !x.contains("</mzML>") {
        return Err(ReadError::Damaged("this mzML file is cut short. Copy or convert it again".into()));
    }
    let groups: Vec<(String, &str)> = xml::each(&x, "referenceableParamGroup").filter_map(|g| Some((xml::attribute(g, "id")?, xml::inner(g)))).collect();
    let run = xml::each(&x, "run").next().unwrap_or("");
    let list = xml::each(run, "chromatogramList").next().unwrap_or("");
    let (mut found, mut bad, mut machine, mut uneven, mut room) = (vec![], vec![], vec![], vec![], ROOM);
    for e in xml::each(list, "chromatogram") {
        let id = xml::attribute(e, "id").unwrap_or_default();
        let say = about(&e[..e.find("<binaryDataArrayList").unwrap_or(e.len())], &groups);
        if ["MS:1003019", "MS:1003020", "MS:1002715"].iter().any(|a| has(&say, a)) {
            machine.push(id);
            continue;
        }
        match one(e, &groups, &mut room) {
            Ok((s, moved)) => {
                if moved {
                    uneven.push(short(&id));
                }
                found.push((rank(&say), id, s))
            }
            Err(why) => bad.push(format!("{} {why}", short(&id))),
        }
    }
    let mut notes = vec![];
    if found.is_empty() {
        if let Some(s) = total(run, &groups) {
            notes.push("This file lists no chromatogram that can be read. The total ion current was put together from its spectra.".into());
            found.push((2, "TIC".into(), s));
        }
    }
    if found.is_empty() {
        return Err(if bad.is_empty() { ReadError::NotThisFormat(format!("this mzML file holds no chromatogram. {INSTEAD}")) } else { none_read("no chromatogram in this mzML file could be read", &bad, INSTEAD) });
    }
    found.sort_by_key(|f| f.0);
    let names: Vec<String> = found.iter().map(|f| short(&f.1)).collect();
    let signals = found.into_iter().zip(&names).map(|((_, id, s), n)| Signal { name: if n.trim().is_empty() { "Signal".into() } else if names.iter().filter(|m| *m == n).count() > 1 { id } else { n.clone() }, ..s }).collect();
    let spectra = xml::each(run, "spectrumList").next().and_then(|l| xml::attribute(l, "count")).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    if spectra > 0 {
        notes.push(format!("The file also holds {spectra} spectra, which are not shown."));
    }
    if !uneven.is_empty() {
        notes.push(format!("Measured at uneven times, and drawn again at even steps: {}. The top of a narrow peak can come out a little lower.", listed(&uneven)));
    }
    if !machine.is_empty() {
        notes.push(format!("Traces of the instrument itself are not shown: {}.", listed(&machine)));
    }
    if !bad.is_empty() {
        notes.push(format!("Not read: {}.", listed(&bad)));
    }
    let sample = xml::each(&x, "sample").find_map(|s| xml::attribute(s, "name")).filter(|s| !s.trim().is_empty()).unwrap_or_default();
    Ok(Read { format: "mzML", sample, acquired: xml::attribute(run, "startTimeStamp").unwrap_or_default(), signals, notes, ..Read::default() })
}
