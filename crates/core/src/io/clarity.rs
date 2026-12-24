//! DataApex Clarity chromatograms (`.prm`): a short head, then one tree of named branches and
//! values that holds the run, its method and its log. Worked out from the bytes of real files and
//! checked against the AIA files Clarity wrote for them.
use super::{le, listed, none_read, xml, zip::gunzip, Read, ReadError};
use crate::model::{Signal, Spectra};
use std::{cell::Cell, collections::HashMap};

/// Every text starts with this, then its length.
const TEXT: &[u8] = b"\xFF\xFE\xFF";
/// Where the tree starts.
const TREE: usize = 0x100;
/// No real tree is this deep. The real ones reach 14.
const DEEP: usize = 60;
/// The most that all names together may take, and all points of the file once unpacked.
const NAMES: usize = 64 << 20;
const ROOM: usize = 512 << 20;
const CUT: &str = "the file ends in the middle of its tree";
const ODD: &str = "this Clarity file is laid out in a way this version does not know. Export it from Clarity as AIA (.cdf) and open that";

pub fn is(b: &[u8]) -> bool {
    b.starts_with(&[0x5A, 0xA5]) && b.get(TREE..TREE + 3) == Some(TEXT)
}

enum Value<'a> {
    Whole(i64),
    Number(f64),
    Text(String),
    Bytes(&'a [u8]),
}

/// All values of the file by the path of their branch, as in "Data/Detector1.DetName".
struct Tree<'a> {
    b: &'a [u8],
    at: usize,
    values: HashMap<String, Value<'a>>,
    /// How many bytes the names take so far, and how many points may still take.
    names: usize,
    room: Cell<usize>,
    /// Something stands here that no known file has. Without it, a tree that stops was cut off.
    odd: bool,
}

impl<'a> Tree<'a> {
    fn odd<T>(&mut self) -> Option<T> {
        self.odd = true;
        None
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn whole(&mut self, bytes: usize) -> Option<usize> {
        le(self.take(bytes)?, 0, bytes)
    }
    fn text(&mut self) -> Option<String> {
        if self.take(3)? != TEXT {
            return self.odd();
        }
        // A length that does not fit gives way to a longer one.
        let mut n = self.whole(1)?;
        for (full, bytes) in [(0xFF, 2), (0xFFFF, 4)] {
            if n == full {
                n = self.whole(bytes)?;
            }
        }
        let wide: Vec<u16> = self.take(n.checked_mul(2)?)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&wide))
    }
    /// A branch: its name, how many branches and values it has, then those.
    fn branch(&mut self, path: &str, deep: usize) -> Option<()> {
        let name = self.text()?;
        let (branches, values) = (self.whole(4)?, self.whole(4)?);
        // The first one is only called "Root".
        let path = if deep == 0 { String::new() } else if path.is_empty() { name } else { format!("{path}/{name}") };
        self.names += path.len();
        if deep > DEEP || self.names > NAMES {
            return self.odd();
        }
        for _ in 0..branches {
            self.branch(&path, deep + 1)?;
        }
        for _ in 0..values {
            let n = self.whole(1)?;
            let name = String::from_utf8_lossy(self.take(n)?).into_owned();
            let v = match self.whole(1)? {
                1 => Value::Whole(i32::from_le_bytes(self.take(4)?.try_into().ok()?) as i64),
                2 => Value::Number(f64::from_le_bytes(self.take(8)?.try_into().ok()?)),
                3 => Value::Text(self.text()?),
                4 | 5 => {
                    let n = self.whole(4)?;
                    Value::Bytes(self.take(n)?)
                }
                6 => Value::Whole(i64::from_le_bytes(self.take(8)?.try_into().ok()?)),
                _ => return self.odd(),
            };
            self.names += path.len() + name.len();
            if self.names > NAMES {
                return self.odd();
            }
            self.values.insert(format!("{path}.{name}"), v);
        }
        Some(())
    }

    fn word(&self, path: &str) -> String {
        match self.values.get(path) {
            Some(Value::Text(s)) => s.trim().to_string(),
            _ => String::new(),
        }
    }
    fn number(&self, path: &str) -> Option<f64> {
        match self.values.get(path)? {
            Value::Whole(v) => Some(*v as f64),
            Value::Number(v) => Some(*v),
            _ => None,
        }
    }
    fn count(&self, path: &str) -> Option<usize> {
        self.number(path).filter(|v| (0.0..1e9).contains(v)).map(|v| v as usize)
    }
    /// So many packed single-precision numbers.
    fn floats(&self, path: &str, n: usize) -> Result<Vec<f32>, String> {
        let Some(Value::Bytes(b)) = self.values.get(path) else { return Err("its points are not there".into()) };
        let size = n.checked_mul(4).filter(|s| *s <= self.room.get()).ok_or("it is larger than any trace")?;
        self.room.set(self.room.get() - size);
        let raw = gunzip(b, size).map_err(|e| e.to_string())?;
        let v: Vec<f32> = raw.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if v.len() != n || raw.len() % 4 != 0 {
            Err(format!("it should have {n} points and has {}", v.len()))
        } else if v.iter().any(|x| !x.is_finite()) {
            Err("some of its points are not numbers".into())
        } else {
            Ok(v)
        }
    }

    fn signal(&self, k: usize, notes: &mut Vec<String>) -> Result<Signal, String> {
        let at = |what: &str| format!("Data/Detector{k}.{what}");
        let n = self.count(&at("RAWSize")).filter(|n| *n > 1).ok_or("it holds no points")?;
        let per_min = self.number(&at("MinTicks")).filter(|v| *v > 0.0 && v.is_finite()).ok_or("its rate is missing")?;
        if self.count(&at("DStep")).is_some_and(|s| s != 1) {
            return Err("it was thinned out by Clarity in a way this version does not know".into());
        }
        let values = self.floats(&at("RAWData6"), n)?;
        let mut name = self.word(&at("DetName"));
        // Clarity can keep a second copy that was changed afterwards.
        if matches!((self.values.get(&at("RAWData6")), self.values.get(&at("PRMData"))), (Some(Value::Bytes(a)), Some(Value::Bytes(b))) if a != b) {
            notes.push(format!("{name}: Clarity also keeps a changed copy of this trace. The one shown is as recorded."));
        }
        let units = self.units(k, &name);
        if let Some(nm) = self.wavelength(k, &name) {
            name = format!("{name}, {nm} nm");
        }
        Ok(Signal { name: if name.is_empty() { format!("Detector {k}") } else { name }, units, start_min: 0.0, step_min: 1.0 / per_min, values: values.into_iter().map(f64::from).collect(), ..Signal::default() })
    }

    /// Clarity keeps every detector as a voltage, but names the absorbance detectors of Agilent
    /// in mAU, in its own exports too.
    fn units(&self, k: usize, name: &str) -> String {
        if ["DAD:", "VWD:", "MWD:"].iter().any(|d| name.starts_with(d)) {
            return "mAU".into();
        }
        let home = format!("Method/Method0/Method/Instrument/Detector{k}/");
        // The branch of the detector itself has its name, and beside it a branch with its unit.
        let own = self.values.iter().filter(|(p, v)| p.starts_with(&home) && p.ends_with(".Name") && matches!(v, Value::Text(s) if s == name)).map(|(p, _)| &p[..p.len() - 5]).min();
        let unit = own.and_then(|own| ["Units", "m_Units"].iter().find_map(|u| {
            let base = self.word(&format!("{own}/{u}.strBaseUnit"));
            let part = self.number(&format!("{own}/{u}.nCoefToBase"))?;
            let prefix = [(1.0, ""), (1e-3, "m"), (1e-6, "\u{b5}"), (1e-9, "n"), (1e-12, "p")].iter().find(|p| (part / p.0 - 1.0).abs() < 1e-9)?.1;
            (!base.is_empty()).then(|| format!("{prefix}{base}"))
        }));
        unit.unwrap_or_else(|| "units".into())
    }

    /// The wavelength of "DAD: Signal B" stands in the method sent to the detector, as that of SigB.
    fn wavelength(&self, k: usize, name: &str) -> Option<String> {
        let letter = name.split_once(": Signal ")?.1;
        let sent = self.word(&format!("Method/Method0/Method/Instrument/Detector{k}/NewConfig.m_sMethodXML"));
        let sent = if sent.contains("&lt;") { xml::plain(&sent) } else { sent };
        let after = sent.split_once(&format!("<ID>Sig{letter}</ID><Wavelength>"))?.1;
        let nm = after.split('<').next()?.trim();
        nm.parse::<f64>().ok().filter(|v| (100.0..2000.0).contains(v)).map(|_| nm.to_string())
    }

    fn spectra(&self) -> Result<Option<Spectra>, String> {
        let (Some(rows), Some(n)) = (self.count("PDA.TPoints"), self.count("PDA.SPoints")) else { return Ok(None) };
        let number = |what: &str| self.number(&format!("PDA.{what}")).filter(|v| v.is_finite()).ok_or_else(|| format!("{what} is missing"));
        if rows < 2 || n < 2 {
            return Ok(None);
        }
        let (from, to, rate) = (number("WaveFrom")?, number("WaveTo")?, number("SampleRate")?);
        if !(to > from && from > 0.0 && rate > 0.0) || number("AbsorbanceMultiplier").is_ok_and(|m| m != 1.0) {
            return Err("their wavelengths, pace or scale are not laid out as expected".into());
        }
        let values = self.floats("PDA.DataFloat", rows.checked_mul(n).ok_or("there are too many")?)?;
        Ok(Some(Spectra { units: "mAU".into(), start_min: 0.0, step_min: 1.0 / (rate * 60.0), times: rows, start_nm: from, step_nm: (to - from) / (n - 1) as f64, wavelengths: n, values, ..Spectra::default() }))
    }
}

/// Day, month, year with the day of the week above it, then seconds, minutes and hours.
fn moment(b: &[u8]) -> Option<String> {
    let (day, month, year, second, minute, hour) = (b.get(4)?, b.get(5)?, le(b, 6, 2)? & 0xFFF, b.get(8)?, b.get(9)?, b.get(10)?);
    ((1..=31).contains(day) && (1..=12).contains(month) && (1990..2100).contains(&year) && *hour < 24 && *minute < 60 && *second < 60)
        .then(|| format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"))
}

pub fn read(b: &[u8]) -> Result<Read, ReadError> {
    let mut t = Tree { b, at: TREE, values: HashMap::new(), names: 0, room: Cell::new(ROOM), odd: false };
    if t.branch("", 0).is_none() {
        return Err(if t.odd { ReadError::NotThisFormat(ODD.into()) } else { ReadError::Damaged(CUT.into()) });
    }
    let detectors = t.count("Data.Detectors").unwrap_or(0).min(256);
    let (mut signals, mut bad, mut notes) = (vec![], vec![], vec![]);
    for k in 1..=detectors {
        match t.signal(k, &mut notes) {
            Ok(s) => signals.push(s),
            Err(e) => bad.push(format!("{} ({e})", t.word(&format!("Data/Detector{k}.DetName")))),
        }
    }
    if signals.is_empty() {
        return Err(if bad.is_empty() { ReadError::NotThisFormat("this Clarity file holds no trace".into()) } else { none_read("no trace in this Clarity file can be read", &bad, "Export it from Clarity as AIA (.cdf) and open that") });
    }
    if !bad.is_empty() {
        notes.push(format!("Not shown, because they could not be read: {}.", listed(&bad)));
    }
    let spectra = t.spectra().unwrap_or_else(|e| {
        notes.push(format!("The spectra in this file could not be read: {e}"));
        None
    });
    let status = t.count("ChromInfo/ChromInfo/Signals.Count").unwrap_or(0);
    if status > 0 {
        let names: Vec<String> = (0..status.min(64)).map(|i| t.word(&format!("ChromInfo/ChromInfo/Signals/{i}.AxisName"))).filter(|n| !n.is_empty()).collect();
        notes.push(format!("The file also holds traces of the instrument itself, which are not shown: {}.", if names.is_empty() { status.to_string() } else { listed(&names) }));
    }
    let sample = t.word(".Sample");
    // "C:\...\Methods\Purity - #3;   15/04/2026", where 3 counts the versions.
    let method = t.word("AcquisitionMethodFileInfo.MethodFileName");
    let method = method.split(';').next().unwrap_or("").rsplit(['\\', '/']).next().unwrap_or("").trim();
    Ok(Read {
        format: "DataApex Clarity",
        sample: if sample.is_empty() { t.word(".SampleID") } else { sample },
        acquired: moment(b).unwrap_or_default(),
        operator: t.word(".Analyst"),
        method: method.into(),
        signals,
        spectra,
        notes,
        ..Read::default()
    })
}
