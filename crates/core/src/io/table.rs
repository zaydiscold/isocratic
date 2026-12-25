//! Text traces: time in one column, one or more signals after it. Knows how the text exports of
//! LabSolutions, Chromeleon and Empower are laid out, and reads the sample details above the numbers.
//!
//! A text file says little about itself, so whatever had to be assumed, left out or filled in ends
//! up in `notes`, for the reader of the result to see.
use super::{drawn, Read, ReadError};
use crate::engine::side_by_side;
use crate::model::{Hints, Signal, Spectra, VendorPeak};
use std::collections::HashMap;

/// The number in one cell. The sign that does not mark decimals may only group thousands, so
/// "1,234.5" and "1.234,5" are read right and "0,5" is never taken for 5.
pub(super) fn number(s: &str, point: char) -> Option<f64> {
    // Nearly every cell of a long file is this plain, and none of what follows applies to it.
    if point == '.' && s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'.' | b'-' | b'+' | b'e' | b'E')) {
        return s.parse().ok().filter(|v: &f64| v.is_finite());
    }
    let s = s.trim().trim_matches('"').trim();
    if s.contains('\u{2212}') {
        return number(&s.replace('\u{2212}', "-"), point);
    }
    let groups = |c: char| matches!(c, '\'' | '\u{2019}' | '\u{a0}' | '\u{202f}' | ' ') || c == if point == '.' { ',' } else { '.' };
    if !s.contains(|c: char| c == ',' || groups(c)) {
        // "inf" and "nan" are words here, not numbers.
        return s.parse().ok().filter(|v: &f64| v.is_finite());
    }
    let (whole, rest) = s.split_once(point).map_or((s, None), |(a, b)| (a, Some(b)));
    let digits = whole.trim_start_matches(['-', '+']);
    let mut plain = whole[..whole.len() - digits.len()].to_string();
    let mut parts = digits.split(groups);
    let first = parts.next()?;
    let mut grouped = false;
    plain.push_str(first);
    for p in parts {
        if p.len() != 3 || !p.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        grouped = true;
        plain.push_str(p);
    }
    if grouped && (first.is_empty() || first.len() > 3 || first.starts_with('0')) {
        return None;
    }
    if let Some(r) = rest {
        plain.push('.');
        plain.push_str(r);
    }
    plain.parse().ok().filter(|v: &f64| v.is_finite())
}

/// A time cell: a number, or a clock such as 1:05.2 or 0:01:05, which comes out in minutes.
fn clock(s: &str, point: char) -> Option<f64> {
    let s = s.trim().trim_matches('"');
    if !s.contains(':') {
        return number(s, point);
    }
    let parts: Vec<f64> = s.split(':').map(|p| number(p, point).filter(|v| *v >= 0.0)).collect::<Option<_>>()?;
    match parts[..] {
        [m, s] => Some(m + s / 60.0),
        [h, m, s] => Some(h * 60.0 + m + s / 60.0),
        _ => None,
    }
}

/// The cells of a line. A separator inside quotes belongs to the cell.
pub(super) fn cells(l: &str, sep: char) -> Vec<&str> {
    if sep == ' ' {
        return l.split_whitespace().collect();
    }
    let mut quoted = false;
    l.split(|c: char| {
        quoted ^= c == '"';
        c == sep && !quoted
    }).map(|c| c.trim().trim_matches('"').trim()).collect()
}

/// How many of these make a minute, when a heading such as "Time (s)", "time_ms" or "Time/min" says.
pub(crate) fn per_minute(label: &str) -> Option<f64> {
    label.to_lowercase().split(|c: char| !c.is_alphanumeric()).find_map(|w| match w {
        "min" | "mins" | "minute" | "minutes" | "minuten" | "minuti" | "minuto" | "minutos" | "\u{5206}" | "\u{5206}\u{949f}" | "\u{5206}\u{9418}" | "\u{bd84}" => Some(1.0),
        "s" | "sec" | "secs" | "second" | "seconds" | "sek" | "sekunde" | "sekunden" | "seconde" | "secondes" | "seconden" | "secondi" | "segundo" | "segundos" | "\u{79d2}" | "\u{cd08}" => Some(60.0),
        "ms" | "msec" | "msecs" | "millisecond" | "milliseconds" => Some(60_000.0),
        "h" | "hr" | "hrs" | "hour" | "hours" | "std" | "stunde" | "stunden" | "heure" | "heures" | "hora" | "horas" => Some(1.0 / 60.0),
        _ => None,
    })
}

/// What a heading such as "Volume (ml)" counts, when that is not time.
fn volume(label: &str) -> Option<&'static str> {
    label.to_lowercase().split(|c: char| !c.is_alphanumeric()).find_map(|w| match w {
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => Some("ml"),
        "\u{b5}l" | "\u{3bc}l" | "ul" => Some("\u{b5}l"),
        "cv" => Some("CV"),
        _ => None,
    })
}

/// The tables ChemStation writes beside a run look like traces, and are none.
fn not_a_trace(lines: &[&str]) -> Option<&'static str> {
    let first = cells(lines.first()?, ',');
    if first[0] == "Sample Name" && lines.iter().any(|l| l.starts_with("\"Acq. Instrument\"")) {
        return Some("this is the page ChemStation writes about a run (Report00.CSV), not a trace. Open the .ch file in the same folder, or drop the whole .D folder");
    }
    // Number, retention time, type such as "BV", width, area, height, area percent. No heading.
    let peak = |(i, l): (usize, &&str)| {
        let c = cells(l, ',');
        c.len() >= 6 && c[0].parse() == Ok(i + 1) && !c[2].is_empty() && c[2].len() <= 5 && c[2].bytes().all(|b| b.is_ascii_alphabetic() || b == b' ') && c[1].parse::<f64>().is_ok() && c[4].parse::<f64>().is_ok()
    };
    lines.iter().enumerate().all(peak).then_some("this is a ChemStation peak table (REPORT01.CSV), not a trace. Open the .ch file in the same folder, or drop the whole .D folder. To set these peaks beside ours, save the report as text or XML")
}

/// What detectors count in.
fn is_unit(u: &str) -> bool {
    matches!(u.to_lowercase().as_str(), "mau" | "au" | "a.u." | "uau" | "\u{b5}au" | "\u{3bc}au" | "v" | "mv" | "uv" | "\u{b5}v" | "\u{3bc}v" | "nv" | "a" | "ua" | "\u{b5}a" | "na" | "pa" | "fa" | "counts" | "cps" | "rfu" | "eu" | "riu" | "nriu" | "uriu" | "\u{b5}riu" | "lu" | "abs" | "%" | "us" | "\u{b5}s" | "ms" | "us/cm" | "\u{b5}s/cm" | "ms/cm")
}

/// Splits "Signal (mAU)", "Signal/mAU" or "Signal, mAU" into the name and its unit.
fn name_and_unit(title: &str) -> Option<(&str, &str)> {
    let (n, u) = title.rsplit_once(['(', '[']).map(|(n, u)| (n, u.trim_end_matches([')', ']']))).or_else(|| title.rsplit_once(['/', ',']).filter(|(_, u)| is_unit(u.trim())))?;
    Some((n.trim(), u.trim())).filter(|(n, u)| !n.is_empty() && !u.is_empty())
}

/// The peak table LabSolutions prints for this detector, in the same unit as its trace.
fn peak_table(lines: &[&str], sep: char, point: char, detector: &str, times: f64) -> Vec<VendorPeak> {
    let ours = |l: &&str| l.strip_prefix("[Peak Table(").and_then(|r| r.split_once(')')).is_some_and(|(n, _)| n == detector || format!("{n}-Ch1") == detector || n == format!("PDA-{detector}"));
    let Some(at) = lines.iter().position(|l| ours(l)) else { return vec![] };
    let rest = &lines[at + 1..];
    let Some(h) = rest.iter().take(3).position(|l| l.starts_with("Peak#")) else { return vec![] };
    let head = cells(rest[h], sep);
    let column = |n: &str| head.iter().position(|h| *h == n);
    let (Some(time), Some(area)) = (column("R.Time"), column("Area")) else { return vec![] };
    let mut out: Vec<VendorPeak> = rest[h + 1..].iter().map(|l| cells(l, sep)).take_while(|c| c[0].parse::<u32>().is_ok()).filter_map(|c| {
        let num = |i: usize| c.get(i).and_then(|v| number(v, point));
        Some(VendorPeak {
            number: c[0].parse().ok()?,
            retention_min: num(time)?,
            kind: column("Mark").and_then(|i| c.get(i)).unwrap_or(&"").to_string(),
            area: num(area)? * times,
            height: column("Height").and_then(num).unwrap_or(0.0) * times,
            ..VendorPeak::default()
        })
    }).collect();
    let total: f64 = out.iter().map(|p| p.area).sum();
    out.iter_mut().for_each(|p| p.area_percent = 100.0 * p.area / total);
    out
}

fn is_time(label: &str) -> bool {
    label.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| {
        matches!(w, "time" | "rt" | "retention" | "min" | "minutes" | "minuten" | "minutos" | "minuti" | "sec" | "seconds" | "temps" | "tiempo" | "tempo" | "tijd")
            // Zeit and Retentionszeit, then the word in Chinese, Japanese and Korean.
            || w.ends_with("zeit") || ["\u{65f6}\u{95f4}", "\u{6642}\u{9593}", "\u{c2dc}\u{ac04}"].iter().any(|t| w.contains(t))
    })
}

/// A heading that says where along the run a row belongs: in time or in volume.
fn is_run(label: &str) -> bool {
    is_time(label) || volume(label).is_some()
}

/// Nothing but a unit of time or volume, such as "min" or "[ml]".
fn is_bare_unit(cell: &str) -> bool {
    let c = cell.trim_matches(|c| matches!(c, '(' | ')' | '[' | ']')).trim();
    c.chars().all(|c| c.is_alphanumeric()) && (per_minute(c).is_some() || volume(c).is_some())
}

/// A column of areas belongs to a table of peaks.
fn is_area(label: &str) -> bool {
    label.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "area" | "fl\u{e4}che" | "flaeche" | "aire" | "\u{e1}rea" | "oppervlak" | "\u{9762}\u{79ef}" | "\u{9762}\u{7a4d}"))
}

/// An unbroken run of lines that hold a time and at least one more cell. Lines from `from` up to but
/// not including `to`, of which `lost` hold no time that can be read.
#[derive(Clone, Copy)]
struct Block {
    from: usize,
    to: usize,
    lost: usize,
}

fn blocks(lines: &[&str], sep: char, point: char, at: usize) -> Vec<Block> {
    let mut out = vec![];
    // Where it began, the line after its last time, its first and last time, and how many lines had none.
    let mut open: Option<(usize, usize, [f64; 2], usize)> = None;
    let mut close = |o: Option<(usize, usize, [f64; 2], usize)>| if let Some((from, to, _, lost)) = o.filter(|o| o.1 - o.0 >= 10) {
        out.push(Block { from, to, lost });
    };
    for (i, l) in lines.iter().enumerate() {
        let t = time_in(l, sep, point, at);
        open = match (open, t) {
            (o, None) => o,
            // A few lines without a time do not end a table whose time goes on after them, nor does the
            // head of a new page when the time goes on in step. Time that starts over is the next run in
            // the same file.
            (Some((from, to, [first, last], lost)), Some(t)) if t >= last - last.abs() / 2.0 && (i == to || t > last && i - from >= 10 && (i - to <= 3 || (t - last) * ((to - from - lost - 1) as f64) <= 3.0 * (last - first))) => Some((from, i + 1, [first, t], lost + i - to)),
            (o, Some(t)) => {
                close(o);
                Some((i, i + 1, [t, t], 0))
            }
        };
    }
    close(open);
    out
}

/// The time on a line, when it holds one and at least one more cell.
fn time_in(l: &str, sep: char, point: char, at: usize) -> Option<f64> {
    if sep != ' ' && at == 0 && !l.contains('"') {
        // The usual case, without a list of all cells.
        let (t, _) = l.split_once(sep)?;
        return clock(t, point);
    }
    let c = cells(l, sep);
    if c.len() < 2 { None } else { clock(c.get(at)?, point) }
}

/// How well a separator and a decimal sign explain these lines: rows whose time goes up, then
/// cells that are numbers.
fn score(lines: &[&str], sep: char, point: char, at: usize) -> (usize, usize) {
    let (mut up, mut full, mut last) = (0, 0, f64::MAX);
    for l in lines {
        let c = cells(l, sep);
        let t = c.get(at).filter(|_| c.len() >= 2).and_then(|t| clock(t, point));
        let values = c.iter().enumerate().filter(|(i, v)| *i != at && number(v, point).is_some()).count();
        if t.is_some_and(|t| t > last) && values > 0 {
            up += 1;
            full += values;
        }
        last = t.unwrap_or(f64::MAX);
    }
    (up, full)
}

/// How LabSolutions heads a wavelength taken from the diode array.
const DIODES: &str = "[PDA Multi Chromatogram";

const SEPARATORS: [char; 4] = ['\t', ';', ',', ' '];

/// The time need not come first. A heading can say which column holds it, and the lines below have
/// to bear that out.
fn elsewhere(lines: &[&str]) -> Option<(char, usize)> {
    lines.iter().take(300).enumerate().find_map(|(i, l)| SEPARATORS.into_iter().find_map(|sep| {
        let head = cells(l, sep);
        let at = head.iter().take(9).position(|h| is_run(h)).filter(|k| *k > 0)?;
        if head.iter().any(|h| is_area(h) || ['.', ','].iter().any(|p| number(h, *p).is_some())) {
            return None;
        }
        let below = &lines[i + 1..(i + 13).min(lines.len())];
        let fits = |p: char| below.iter().filter(|l| { let c = cells(l, sep); (sep != ' ' || c.len() == head.len()) && c.get(at).is_some_and(|t| clock(t, p).is_some()) }).count();
        (fits('.').max(fits(',')) >= 8).then_some((sep, at))
    }))
}

/// The separator, the decimal sign and the column of the time.
fn layout(lines: &[&str]) -> Result<(char, char, usize), ReadError> {
    // The middle of a long file is as good as all of it.
    let mid = lines.len() / 2;
    let sample = &lines[mid.saturating_sub(1500)..(mid + 1500).min(lines.len())];
    let told = elsewhere(lines);
    // Beside tabs, a space is no separator. It would close up the cells that are empty.
    let tabs = 2 * sample.iter().filter(|l| l.contains('\t')).count() > sample.len();
    let best = |lines: &[&str]| {
        let mut best = ((0, 0), ' ', '.', 0);
        for sep in SEPARATORS.into_iter().filter(|s| *s != ' ' || !tabs) {
            for point in ['.', ','] {
                for at in [0].into_iter().chain(told.filter(|t| t.0 == sep).map(|t| t.1)) {
                    let s = score(lines, sep, point, at);
                    if s > best.0 || at > 0 && s.0 > 0 && s.0 >= best.0 .0 {
                        best = (s, sep, point, at);
                    }
                }
            }
        }
        best
    };
    let mut found = best(sample);
    if found.0 .0 < 9 {
        found = best(lines);
    }
    let (_, sep, point, at) = found;
    if found.0 .0 < 9 {
        return Err(ReadError::NotThisFormat(nothing(lines).into()));
    }
    // "1,234" can be a thousand or a little over one. Something else in the file has to tell.
    if point == '.' && score(lines, sep, '.', at) == score(lines, sep, ',', at) {
        if let Some(odd) = lines.iter().flat_map(|l| cells(l, sep)).find(|c| c.contains(',') && number(c, '.').is_some()) {
            return Err(ReadError::NotThisFormat(format!("\"{odd}\" could mean {} or {}, and nothing else in the file tells which. Export it again without thousands separators", number(odd, '.').unwrap_or(0.0), number(odd, ',').unwrap_or(0.0))));
        }
    }
    Ok((sep, point, at))
}

/// Why a text without a trace holds none, as far as that can be seen.
fn nothing(lines: &[&str]) -> &'static str {
    if lines.is_empty() {
        return "this file is empty";
    }
    if heads_peaks(lines) {
        return PEAKS;
    }
    let rows = lines.iter().filter(|l| l.contains(|c: char| c.is_ascii_digit())).count();
    if rows == 0 && lines.len() < 5 {
        return "this file holds headings and no numbers. The export was empty";
    }
    let short = lines.iter().filter(|l| SEPARATORS.iter().any(|s| cells(l, *s).iter().filter(|c| number(c, '.').or_else(|| number(c, ',')).is_some()).count() > 1)).count();
    if (2..30).contains(&short) && 2 * short >= lines.len() {
        return "this table is too short for a trace, which needs at least 30 rows. It may be a list of peaks. Export the chromatogram itself, as time and signal or as AIA/ANDI (.cdf)";
    }
    let alone = |l: &&&str| ['.', ','].iter().any(|p| number(l, *p).is_some());
    if lines.len() >= 30 && lines.iter().filter(alone).count() * 10 >= lines.len() * 9 {
        return "this file holds one column of numbers and no times. Put the time in minutes in front of every value and open it again";
    }
    let falls = |sep: char, p: char| {
        let t: Vec<f64> = lines.iter().filter_map(|l| time_in(l, sep, p, 0)).collect();
        t.len() >= 30 && t.windows(2).all(|w| w[1] < w[0])
    };
    if SEPARATORS.iter().any(|s| falls(*s, '.') || falls(*s, ',')) {
        return "the times run backwards in this file. Sort it by time, lowest first, and open it again";
    }
    "no columns of time and signal found. Export the trace itself as two columns, time and signal, or as AIA/ANDI (.cdf)"
}

const PEAKS: &str = "this is a table of peaks, not a trace. Export the chromatogram itself, as time and signal or as AIA/ANDI (.cdf)";

/// A heading over the names of compounds.
fn is_who(label: &str) -> bool {
    matches!(label.trim().to_lowercase().as_str(), "target" | "compound" | "compound name" | "peak name" | "component")
}

/// Whether a line here heads a table of peaks: a time beside an area or a name.
fn heads_peaks(lines: &[&str]) -> bool {
    lines.iter().take(200).any(|l| SEPARATORS[..3].iter().any(|sep| {
        let c = cells(l, *sep);
        c.len() > 1 && c.iter().any(|h| is_area(h) || is_who(h)) && c.iter().any(|h| is_time(h) || h.eq_ignore_ascii_case("tr"))
    }))
}

/// The lines above a table that say what its columns are: names, units, and what Origin calls
/// comments, which there name the sample.
#[derive(Default)]
struct Heading<'a> {
    names: Vec<&'a str>,
    units: Vec<&'a str>,
    remarks: Vec<&'a str>,
}

impl<'a> Heading<'a> {
    fn above(lines: &[&'a str], from: usize, sep: char, at: usize) -> Self {
        let is_number = |c: &&str| ['.', ','].iter().any(|p| clock(c, *p).is_some());
        let rows: Vec<Vec<&str>> = lines[..from].iter().rev().take(5).map(|l| cells(l, sep)).take_while(|c| c.len() > 1 && !c.get(at).is_some_and(is_number)).collect();
        let place = |r: &Vec<&'a str>| r.get(at).copied().unwrap_or("");
        // "min, mAU" is a line of units. "mL, Channel, Value" is one of names, unless names stand above it.
        let all_units = |r: &Vec<&str>| r.iter().all(|c| c.is_empty() || is_bare_unit(c) || is_unit(c));
        let unit = rows.iter().enumerate().position(|(i, r)| is_bare_unit(place(r)) && !r.iter().any(is_number) && (all_units(r) || rows[i + 1..].iter().any(|r| is_run(place(r)) && !r.iter().any(is_number))));
        let name = rows.iter().enumerate().skip(unit.map_or(0, |u| u + 1)).find(|(_, r)| is_run(place(r)) && !r.iter().any(is_number)).map(|r| r.0)
            // Named in a way we do not know, but as wide as the units below it.
            .or_else(|| unit.map(|u| u + 1).filter(|n| rows.get(*n).is_some_and(|r| r.len() == rows[n - 1].len() && (r.len() > 2 || place(r).len() < 3))))
            .or_else(|| unit.is_none().then_some(0).filter(|_| !rows.is_empty()));
        let nearest = unit.or(name).unwrap_or(0).min(name.unwrap_or(usize::MAX));
        let remark = (0..nearest).find(|i| place(&rows[*i]).is_empty());
        let row = |i: Option<usize>| i.map(|i| rows[i].clone()).unwrap_or_default();
        Heading { names: row(name), units: row(unit), remarks: row(remark) }
    }
    fn name(&self, c: usize) -> &'a str {
        self.names.get(c).copied().unwrap_or("")
    }
    fn unit(&self, c: usize) -> &'a str {
        self.units.get(c).copied().unwrap_or("").trim_matches(|c| matches!(c, '(' | ')' | '[' | ']'))
    }
    fn is_run(&self, c: usize) -> bool {
        is_run(self.name(c)) || is_bare_unit(self.unit(c))
    }
}

/// Every column of a table, with nothing (NaN) where a cell holds no number.
struct Grid {
    columns: Vec<Vec<f64>>,
    /// Written as a clock, such as 0:01:05.
    clocked: Vec<bool>,
}

impl Grid {
    fn read(lines: &[&str], sep: char, point: char) -> Result<Self, ReadError> {
        let wide = lines.iter().step_by(lines.len().div_ceil(2000).max(1)).map(|l| cells(l, sep).len()).max().unwrap_or(0);
        if wide > 20_000 {
            return Err(ReadError::NotThisFormat(format!("this table has {wide} columns, which is more than any run has traces")));
        }
        let pieces: Vec<&[&str]> = lines.chunks(20_000).collect();
        let parts = side_by_side(&pieces, |lines| {
            let (mut columns, mut clocked) = (vec![Vec::with_capacity(lines.len()); wide], vec![false; wide]);
            for l in *lines {
                let row = cells(l, sep);
                for (c, all) in columns.iter_mut().enumerate() {
                    let cell = row.get(c).copied().unwrap_or("");
                    let value = clock(cell, point);
                    clocked[c] |= value.is_some() && cell.contains(':');
                    all.push(value.unwrap_or(f64::NAN));
                }
            }
            (columns, clocked)
        });
        let (mut columns, mut clocked) = (vec![Vec::with_capacity(lines.len()); wide], vec![false; wide]);
        for (part, seen) in parts {
            for (c, (all, mut values)) in columns.iter_mut().zip(part).enumerate() {
                clocked[c] |= seen[c];
                all.append(&mut values);
            }
        }
        Ok(Grid { columns, clocked })
    }
    /// From the top as far as it holds numbers, a column that never goes back.
    fn rises(&self, c: usize) -> bool {
        let v = &self.columns[c];
        let n = v.iter().take_while(|v| v.is_finite()).count();
        n >= 10 && v[n..].iter().all(|v| v.is_nan()) && v[..n].windows(2).all(|w| w[1] >= w[0]) && v[0] < v[n - 1]
    }
    fn counts(&self, c: usize) -> bool {
        let v = &self.columns[c];
        v.iter().enumerate().all(|(i, x)| *x == i as f64 + v[0])
    }
    /// A column without a heading that looks like the time of another trace: even steps, about as
    /// long as those of the first one.
    fn passes_for_time(&self, c: usize, time: usize) -> bool {
        let part = |c: usize| { let v = &self.columns[c]; &v[..v.iter().take_while(|v| v.is_finite()).count()] };
        let (a, b) = (part(time), part(c));
        let step = |v: &[f64]| (v[v.len() - 1] - v[0]) / (v.len() - 1) as f64;
        self.rises(c) && self.rises(time) && !self.counts(c) && super::is_even(b) && b.windows(2).all(|w| w[1] > w[0]) && (0.5..=2.0).contains(&(step(b) / step(a))) && (b[0] - a[0]).abs() < 0.2 * (a[a.len() - 1] - a[0])
    }
}

/// The column that tells several runs apart when they stand under one another with every time
/// repeated, as statistics programs write them.
fn key<'a>(lines: &[&'a str], sep: char, at: usize) -> Option<(usize, &'a str)> {
    let rows: Vec<Vec<&str>> = lines.iter().take(4000).map(|l| cells(l, sep)).collect();
    let group = |from: usize| rows[from..].iter().take_while(|r| r.get(at) == rows[from].get(at)).count();
    let first = group(0);
    if first < 2 || first >= rows.len() || group(first) != first {
        return None;
    }
    (0..rows[0].len()).filter(|c| *c != at).find_map(|c| {
        let cell = |i: usize| rows[i].get(c).copied().unwrap_or("");
        let same = (0..first).all(|i| cell(i) == cell(first + i)) && (1..first).any(|i| cell(i) != cell(0));
        same.then(|| (c, cell(0)))
    })
}

/// What vendor software calls the kinds of sample, in our words.
pub fn role(word: &str) -> Option<String> {
    let w = word.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|x| w.contains(x));
    let r = if has(&["blank", "matrix"]) { "blank" } else if has(&["check", "control", "qc"]) { "check" } else if has(&["standard", "cal"]) { "standard" } else if has(&["unknown", "sample"]) { "sample" } else { return None };
    Some(r.into())
}

/// The text of a file with one line end throughout. Empower ends its lines the way old Macs did. A
/// heading that Excel broke inside its quotes becomes one line again.
fn lined(b: &[u8]) -> String {
    let mut text = super::chemstation_report::decode(b);
    if text.contains('\r') {
        // In place, as the file may be large.
        let mut raw = text.into_bytes();
        let (mut to, mut i) = (0, 0);
        while i < raw.len() {
            if raw[i] != b'\r' {
                raw[to] = raw[i];
                to += 1;
            } else if raw.get(i + 1) != Some(&b'\n') {
                raw[to] = b'\n';
                to += 1;
            }
            i += 1;
        }
        raw.truncate(to);
        text = String::from_utf8(raw).unwrap_or_default();
    }
    let top = text.char_indices().nth(4000).map_or(text.len(), |c| c.0);
    if !text[..top].contains('"') {
        return text;
    }
    let (mut head, mut inside, mut broken, mut before) = (String::with_capacity(top), false, 0, '\n');
    let mut all = text[..top].chars().peekable();
    while let Some(c) = all.next() {
        if c == '"' {
            // Quotes only count at the edge of a cell, so an inch in a name does no harm.
            let edge = if inside { matches!(all.peek(), None | Some('\n' | '\t' | ';' | ',')) } else { matches!(before, '\n' | '\t' | ';' | ',' | '\u{feff}') };
            (inside, broken) = if edge { (!inside, 0) } else { (inside, broken) };
        }
        if c == '\n' && inside {
            broken += 1;
            if broken > 3 {
                return text;
            }
            head.push(' ');
        } else {
            head.push(c);
        }
        before = c;
    }
    if inside {
        return text;
    }
    head + &text[top..]
}

/// A table with one column per wavelength. `scale` is what its numbers have to be multiplied by.
fn spectra(lines: &[&str], sep: char, point: char, nm: Vec<f64>, per: f64, scale: f64, units: String) -> Result<Spectra, ReadError> {
    let (mut times, mut values) = (Vec::with_capacity(lines.len()), Vec::with_capacity(lines.len() * nm.len()));
    for l in lines {
        let row = cells(l, sep);
        let t = row.first().and_then(|t| clock(t, point)).map(|t| t / per);
        let before = values.len();
        values.extend(row.iter().skip(1).take(nm.len()).map_while(|v| number(v, point)).map(|v| (v * scale) as f32));
        match t.filter(|_| values.len() == before + nm.len()) {
            Some(t) if times.last().is_none_or(|l| t > *l) => times.push(t),
            Some(_) => return Err(ReadError::NotThisFormat("the times in this file do not keep increasing. Check its time column, or export the run again".into())),
            None => return Err(ReadError::NotThisFormat(format!("a value is missing on the line that starts with \"{}\", so the wavelengths after it cannot be told apart. Export the run again", row.first().unwrap_or(&"")))),
        }
    }
    let step = (nm[nm.len() - 1] - nm[0]) / (nm.len() - 1) as f64;
    let even = nm.iter().enumerate().all(|(i, v)| (v - nm[0] - step * i as f64).abs() <= 0.01 * step);
    let mut out = Spectra { units, start_nm: nm[0], step_nm: step, wavelengths: nm.len(), values, nms: if even { vec![] } else { nm }, ..Spectra::default() };
    super::agilent_uv::set_times(&mut out, times);
    Ok(out)
}

/// The wavelengths in a heading, when it is one of a table of spectra: many, all in order.
fn wavelengths(head: &[&str], point: char) -> Option<Vec<f64>> {
    let all: Vec<f64> = head.iter().skip(1).filter(|h| !h.is_empty()).map(|h| number(h.trim_end_matches("nm"), point)).collect::<Option<_>>()?;
    // LabSolutions writes hundredths of a nanometre.
    let all: Vec<f64> = if all.first().is_some_and(|v| *v >= 10_000.0) { all.iter().map(|v| v / 100.0).collect() } else { all };
    (all.len() >= 20 && all.iter().all(|v| (100.0..=1200.0).contains(v)) && all.windows(2).all(|w| w[1] > w[0])).then_some(all)
}

pub fn read_table(b: &[u8], unit: Option<&str>) -> Result<Read, ReadError> {
    let text = lined(b);
    let text = text.trim_start_matches('\u{feff}');
    if let Some(run) = super::unicorn::read_text(text).or_else(|| super::ezchrom::read(text)) {
        return run;
    }
    // Lines of nothing but separators are empty too.
    let lines: Vec<&str> = text.lines().filter(|l| l.contains(|c: char| !matches!(c, ';' | ',' | '"') && !c.is_whitespace())).collect();
    if let Some(what) = not_a_trace(&lines) {
        return Err(ReadError::NotThisFormat(what.into()));
    }
    let (sep, point, at) = layout(&lines)?;
    let mut found = blocks(&lines, sep, point, at);
    if found.is_empty() {
        return Err(if heads_peaks(&lines) { ReadError::NotThisFormat(PEAKS.into()) } else { ReadError::NotThisFormat("the times in this file do not keep increasing. Check its time column, or export the run again".into()) });
    }
    let mut notes = vec![];

    // "Name <separator> value" lines, from one line up to another.
    let facts = |from: usize, to: usize| -> HashMap<String, String> {
        lines[from..to].iter().rev().filter_map(|l| {
            let (k, v) = l.split_once(sep)?;
            Some((k.trim().trim_matches('"').trim_end_matches(':').to_lowercase(), v.trim().trim_matches('"').to_string())).filter(|(_, v)| !v.is_empty())
        }).collect()
    };
    let mut about = facts(0, found[0].from);
    let mut format = "Text table";
    let section = |b: &Block| lines[..b.from].iter().rposition(|l| l.starts_with('['));
    let shimadzu = lines[0].trim() == "[Header]" && (about.contains_key("application name") || about.get("data file name").is_some_and(|n| n.to_lowercase().ends_with(".qgd")));
    let mut picture = None;
    if shimadzu {
        // LabSolutions writes one section per detector, and others for pressure and temperature.
        format = if about.contains_key("application name") { "LabSolutions text" } else { "GCMSsolution text" };
        picture = found.iter().copied().find(|b| section(b).is_some_and(|i| lines[i].trim() == "[PDA 3D]"));
        found.retain(|b| section(b).is_some_and(|i| lines[i].to_lowercase().contains("chromatogram")));
        if found.is_empty() && picture.is_none() {
            return Err(ReadError::NotThisFormat("this LabSolutions export has no chromatogram section. Tick LC Chromatogram or Chromatogram when exporting".into()));
        }
    } else {
        // Anything shorter beside the trace is a peak table, notes, or another run.
        let longest = *found.iter().rev().max_by_key(|b| b.to - b.from).ok_or_else(|| ReadError::NotThisFormat("no trace found".into()))?;
        let others: Vec<&Block> = found.iter().filter(|b| b.from != longest.from && b.to - b.from >= 50).collect();
        if let Some(b) = others.first() {
            let one = others.len() == 1;
            let edge = |a: &Block, b: &Block| time_in(lines[a.to - 1], sep, point, at) < time_in(lines[b.from], sep, point, at);
            let on = one && if b.from > longest.from { edge(&longest, b) } else { edge(b, &longest) };
            let why = if on { "other lines and a gap in time stand between the two".into() } else { format!("{} time starts over", if one { "its" } else { "their" }) };
            notes.push(format!("This file holds {} that {} not read, because {why}. Put each run in a file of its own.", if one { "a second table".into() } else { format!("{} more tables", others.len()) }, if one { "was" } else { "were" }));
        }
        found = vec![longest];
        // Its headings stand alone on a line, so they are not among the facts.
        let heading = |l: &&str| matches!(cells(l, sep)[0].trim_end_matches(':').to_lowercase().as_str(), "generating data system" | "data vault" | "injection information" | "raw data");
        if lines[..found[0].from].iter().any(heading) {
            format = "Chromeleon text";
        }
        // Empower puts the names on one line and their values on the next.
        let (names, values) = (cells(lines[0], sep), lines.get(1).map(|l| cells(l, sep)).unwrap_or_default());
        let known = |n: &&str| matches!(n.replace(' ', "").to_lowercase().as_str(), "samplename" | "channeldescription" | "channelid" | "det.units" | "acqmethodset");
        if names.iter().any(|n| known(n)) && names.len() == values.len() && found[0].from >= 2 {
            format = "Empower text";
            about.extend(names.iter().zip(&values).map(|(n, v)| (n.to_lowercase().replace(' ', ""), v.to_string())));
        }
    }

    // Some versions of LabSolutions write the diode-array wavelengths in thousandths of a mAU and call
    // them mAU. No detector reaches 10,000 mAU, so a value above that gives it away.
    let diodes: Vec<&Block> = if shimadzu { found.iter().filter(|b| section(b).is_some_and(|i| lines[i].starts_with(DIODES) && lines[i..b.from].iter().any(|l| cells(l, sep)[..] == ["Intensity Units", "mAU"]) && lines[i..b.from].iter().any(|l| cells(l, sep)[..] == ["Intensity Multiplier", "1"]))).collect() } else { vec![] };
    let largest = |b: &&Block| lines[b.from..b.to].iter().filter_map(|l| number(cells(l, sep).get(1)?, point)).fold(0.0f64, |m, v| m.max(v.abs()));
    let micro = diodes.iter().map(largest).any(|v| v > 10_000.0);
    if micro {
        notes.push("LabSolutions wrote the diode-array wavelengths a thousand times too large for the unit it gives, mAU. They were divided by 1000.".into());
    } else if diodes.iter().any(|b| largest(b) > 0.0 && lines[b.from..b.to].iter().all(|l| !cells(l, sep).get(1).is_some_and(|c| c.contains(point)))) {
        notes.push("Check the size of the diode-array wavelengths. They hold only whole numbers, and some versions of LabSolutions write them a thousand times too large.".into());
    }

    // One column per wavelength is a run of spectra, whichever program wrote it.
    let mut all_spectra = None;
    if let Some(b) = picture.or_else(|| (!shimadzu).then_some(found[0])) {
        let over = b.from.saturating_sub(3);
        if let Some((i, nm)) = lines[over..b.from].iter().enumerate().rev().find_map(|(i, l)| Some((over + i, wavelengths(&cells(l, sep), point)?))) {
            let head = cells(lines[i], sep);
            let near = lines[i + 1..b.from].iter().map(|l| cells(l, sep)[0]).chain([head[0]]);
            let said = unit.or(picture.map(|_| "min")).and_then(per_minute).or_else(|| near.clone().find_map(per_minute)).or((format == "Empower text").then_some(1.0));
            let volumes = said.is_none() && near.clone().any(|n| volume(n).is_some());
            // LabSolutions gives the picture no unit. It is in thousandths of a mAU.
            let units = if picture.is_some() { "mAU".into() } else { about.get("det.units").or_else(|| about.get("signal unit")).cloned().unwrap_or_else(|| "units".into()) };
            if !volumes {
                let ends = |i: usize| time_in(lines[i], sep, point, at).unwrap_or(0.0);
                let (first, last) = (ends(b.from), ends(b.to - 1));
                let per = said.unwrap_or_else(|| guess(first, last, b.to - b.from, &mut notes));
                match spectra(&lines[b.from..b.to], sep, point, nm, per, if picture.is_some() { 0.001 } else { 1.0 }, units) {
                    Ok(s) => all_spectra = Some(s),
                    // Traces beside damaged spectra are still worth having.
                    Err(e) if picture.is_some() && !found.is_empty() => notes.push(format!("The spectra in this file could not be read: {e}")),
                    Err(e) => return Err(e),
                }
            }
        }
    }
    if all_spectra.is_some() && !shimadzu {
        found.clear();
    }

    let mut signals = vec![];
    for b in &found {
        let top = section(b).filter(|_| shimadzu);
        let near = top.map(|i| facts(i, b.from)).unwrap_or_default();
        let mut times = near.get("intensity multiplier").and_then(|m| number(m, point).or_else(|| number(m, '.'))).filter(|m| *m > 0.0).unwrap_or(1.0);
        if micro && times == 1.0 && top.is_some_and(|i| lines[i].starts_with(DIODES)) {
            times = 0.001;
        }
        let head = if format == "Empower text" { Heading::default() } else { Heading::above(&lines, b.from, sep, at) };
        if let Some(what) = head.names.get(at).filter(|n| !is_run(n)).and_then(|n| not_time(n)) {
            return Err(ReadError::NotThisFormat(format!("the first column is {what}, not a time. Isocratic reads runs over time, with one row for every moment")));
        }
        if head.names.iter().any(|n| is_area(n)) {
            return Err(ReadError::NotThisFormat(PEAKS.into()));
        }
        // A run beside a shorter first one goes on where the first has ended.
        let goes_on = |l: &&&str| { let c = cells(l, sep); c.get(at).is_some_and(|t| t.is_empty()) && c.iter().skip(at + 2).any(|v| number(v, point).is_some()) };
        let to = b.to + if sep == ' ' { 0 } else { lines[b.to..].iter().take_while(goes_on).count() };
        // What stands between two pages is no row.
        let page = |l: &&str| time_in(l, sep, point, at).is_none() && cells(l, sep).iter().all(|c| !c.is_empty() && clock(c, point).is_none());
        let rows: Vec<&str> = if b.lost > 0 { lines[b.from..to].iter().copied().filter(|l| !page(l)).collect() } else { vec![] };
        let rows = if b.lost > 0 { &rows[..] } else { &lines[b.from..to] };
        let grid = Grid::read(rows, sep, point)?;
        let wide = grid.columns.len();
        if sep == ',' && point == '.' && wide == 4 && grid.columns[at].windows(2).filter(|w| w[0] == w[1]).count() * 2 > grid.columns[at].len() && lines[b.from..b.to].iter().take(500).all(|l| !l.contains(['.', '"'])) {
            return Err(ReadError::NotThisFormat("the comma stands both inside the numbers and between the columns here, so they cannot be told apart. Export it again with a tab or a semicolon between the columns".into()));
        }
        if let Some((c, value)) = key(&lines[b.from..b.to], sep, at) {
            return Err(ReadError::NotThisFormat(format!("several traces stand under one another here, told apart by {}. Give every trace a column of its own, or a file of its own", if head.name(c).is_empty() { format!("\"{value}\"") } else { format!("the column \"{}\"", head.name(c)) })));
        }

        // The time is the first column, unless a heading said otherwise or that one only counts the points.
        let mut first = at;
        if at == 0 && wide > 2 && !head.is_run(0) && grid.counts(0) && grid.rises(1) && (head.is_run(1) || head.name(1).is_empty() && !grid.counts(1)) {
            first = 1;
        }
        // Some files give every trace its own time beside it. Two in a row say the same thing twice.
        let mut runs = vec![first];
        for c in first + 2..wide.saturating_sub(1) {
            let last = runs[runs.len() - 1];
            let between = (last + 1..c).any(|k| !(head.is_run(k) && grid.rises(k)));
            if between && (head.is_run(c) && grid.rises(c) || head.name(c).is_empty() && grid.passes_for_time(c, first)) {
                runs.push(c);
            }
        }
        let own = |c: usize| runs.iter().rev().find(|r| **r < c).copied().unwrap_or(first);
        if let Some(i) = grid.columns[first][..rows.len() - (to - b.to)].windows(2).position(|w| w[1] < w[0]) {
            return Err(ReadError::NotThisFormat(format!("the times in this file do not keep increasing. After {} comes {}, which goes back from there. Check its time column, or export the run again", grid.columns[first][i], grid.columns[first][i + 1])));
        }
        if b.lost > 0 {
            notes.push(format!("{} in the middle of the table {} no time that can be read and {} left out.", if b.lost == 1 { "One line".into() } else { format!("{} lines", b.lost) }, if b.lost == 1 { "holds" } else { "hold" }, if b.lost == 1 { "was" } else { "were" }));
        }

        // Minutes or seconds, or millilitres, for every column of times.
        let mut measures: HashMap<usize, (f64, Option<&'static str>)> = HashMap::new();
        for &r in &runs {
            let t: Vec<f64> = grid.columns[r].iter().copied().filter(|v| v.is_finite()).collect();
            let (Some(from), Some(to)) = (t.first(), t.last()) else { continue };
            let said = unit.and_then(per_minute).or(grid.clocked[r].then_some(1.0)).or_else(|| per_minute(head.unit(r))).or_else(|| per_minute(head.name(r))).or((format == "Empower text" || near.contains_key("start time(min)")).then_some(1.0));
            // Millilitres are no time at all.
            let axis = if said.is_some() { None } else { volume(head.unit(r)).or_else(|| volume(head.name(r))) };
            let per = match (said, axis, measures.get(&first)) {
                (Some(p), ..) => p,
                (None, Some(_), _) => 1.0,
                (None, None, Some(m)) => { measures.insert(r, *m); continue }
                (None, None, None) => guess(*from, *to, t.len(), &mut notes),
            };
            if grid.clocked[r] && !head.name(r).to_lowercase().contains("mm") && lines[b.from..b.to].iter().take(200).all(|l| cells(l, sep).get(r).is_some_and(|c| c.matches(':').count() < 2)) {
                notes.push(format!("Times such as {} were read as minutes and seconds.", cells(lines[b.from], sep).get(r).copied().unwrap_or("0:05")));
            }
            measures.insert(r, (per, axis));
        }

        let mut columns: Vec<(usize, Vec<f64>, Vec<f64>)> = vec![];
        for c in (0..wide).filter(|c| *c != first && !runs.contains(c) && !grid.clocked[*c]) {
            // A second way to say where along the run a row is, or a number for every row.
            if c < first && grid.counts(c) || wide > 2 && head.is_run(c) && grid.rises(c) || shimadzu && head.name(c) == "Relative Intensity" && c > first + 1 {
                continue;
            }
            let (time, all) = (&grid.columns[own(c)], &grid.columns[c]);
            let whole = |i: &usize| time[*i].is_finite() && all[*i].is_finite();
            let Some((a, z)) = (0..all.len()).find(whole).zip((0..all.len()).rfind(whole)) else { continue };
            let have = (a..=z).filter(whole).count();
            if have < 10 || 2 * have < z - a {
                notes.push(format!("{} was left out. Only {have} of its {} rows hold a number.", if head.name(c).is_empty() { format!("Column {}", c + 1) } else { format!("\"{}\"", head.name(c)) }, all.len()));
                continue;
            }
            let (t, y) = (a..=z).filter(|i| time[*i].is_finite()).map(|i| (time[i], all[i])).unzip();
            columns.push((c, t, y));
        }
        // Chromeleon lists the time since the last point beside the signal.
        if columns.len() > 1 {
            columns.retain(|(c, t, y)| {
                let named = head.name(*c).to_lowercase().starts_with("step");
                let per = measures.get(&own(*c)).map_or(1.0, |m| m.0);
                let gaps = t.windows(2).zip(&y[1..]).all(|(w, v)| ((w[1] - w[0]) / per * 60.0 - v).abs() <= 0.02 * v.abs() + 0.011);
                !(named || gaps && y[1..].iter().any(|v| *v > 0.011))
            });
        }
        // OpenChrom writes a retention index for every row, mostly 0, and then one column, or one for
        // every mass or wavelength. It never says which of the two.
        let openchrom = head.name(first).eq_ignore_ascii_case("RT(milliseconds)") && head.name(first + 2) == "RI";
        if openchrom {
            format = "OpenChrom text";
            let traces: Vec<usize> = (first + 3..wide).collect();
            if traces.is_empty() {
                return Err(ReadError::NotThisFormat("this file of OpenChrom holds times and retention indices, and no signal. It may be a list of peaks. In OpenChrom, export the chromatogram itself as CSV".into()));
            }
            if traces.len() > 1 {
                let all = (0..grid.columns[first].len()).map(|i| traces.iter().map(|c| grid.columns[*c][i]).sum()).collect();
                columns = vec![(traces[0], grid.columns[first].clone(), all)];
                notes.push(format!("OpenChrom wrote {} columns, one for every mass or wavelength from {} to {}, and does not say which of the two. The trace shown is all of them together.", traces.len(), head.name(traces[0]), head.name(wide - 1)));
            } else {
                columns.retain(|c| c.0 == traces[0]);
            }
        }
        let one = columns.len() == 1;
        let many = columns.len();
        for (k, (c, t, y)) in columns.into_iter().enumerate() {
            let (per, axis) = measures.get(&own(c)).copied().unwrap_or((1.0, None));
            // A name that is only a unit is one.
            let title = Some(head.name(c)).filter(|h| !h.is_empty() && !(openchrom && number(h, '.').is_some()));
            let in_title = title.and_then(name_and_unit);
            let bare = title.filter(|t| is_unit(t));
            let units = in_title.map(|(_, u)| u).or(Some(head.unit(c)).filter(|u| !u.is_empty())).or(bare).map(String::from);
            let remark = head.remarks.get(c).copied().filter(|r| !r.is_empty());
            // "Value" and "Intensity" say nothing. The section or the channel does.
            let section = top.and_then(|i| lines[i].split_once('(')).map(|(_, n)| n.trim_end().trim_end_matches(']').trim_end_matches(')').to_string()).or_else(|| near.get("m/z").map(|m| m.rsplit(' ').next().unwrap_or(m)).map(|m| if m.starts_with(|c: char| c.is_ascii_digit()) { format!("m/z {m}") } else { m.into() }));
            let light = near.get("wavelength(nm)").filter(|w| number(w, point).is_some()).map(|w| format!(", {w} nm")).unwrap_or_default();
            let channel = about.get("channel").filter(|c| one && !c.is_empty()).cloned();
            let (mut s, uneven): (Signal, bool) = if axis.is_some() && y.iter().all(|v| v.is_finite()) { super::along(&t, y)? } else { (drawn(&t, &y, per)?, false) };
            s.axis = axis.map(String::from);
            if uneven {
                notes.push(super::redrawn(&s));
            }
            s.vendor = section.as_ref().map(|n| peak_table(&lines, sep, point, n, times)).unwrap_or_default();
            s.name = section.map(|s| s + &light).or(channel).or(remark.map(String::from)).or(in_title.map(|(n, _)| n).or(title.filter(|_| bare.is_none())).map(String::from)).unwrap_or_else(|| if one { "Signal".into() } else { format!("Signal {}", if runs.len() > 1 { k + 1 } else { c - first.min(c) }) });
            s.units = near.get("intensity units").cloned().or(units).or_else(|| about.get("signal unit").or_else(|| about.get("det.units")).cloned()).unwrap_or_else(|| {
                // Empower gives no unit. Its absorbance detectors record absorbance units.
                let name = s.name.to_uppercase();
                let light = ["PDA", "TUV", "UV", "2487", "2489", "2996", "2998"].iter().any(|w| name.contains(w));
                if format == "Empower text" && light { "AU" } else if format == "GCMSsolution text" { "counts" } else { "units" }.into()
            });
            if times != 1.0 {
                s.values.iter_mut().for_each(|v| *v *= times);
            }
            signals.push(s);
        }
        // Side by side, runs often share one heading.
        if many > 1 && !shimadzu {
            let from = signals.len() - many;
            let names: Vec<String> = signals[from..].iter().map(|s| s.name.clone()).collect();
            for (i, s) in signals[from..].iter_mut().enumerate().filter(|(i, s)| names.iter().enumerate().any(|(j, n)| j != *i && *n == s.name)) {
                s.name = format!("{} {}", s.name, names[..=i].iter().filter(|n| **n == names[i]).count());
            }
        }
    }
    if signals.is_empty() && all_spectra.is_none() {
        return Err(ReadError::NotThisFormat("no column beside the times holds enough numbers for a trace".into()));
    }
    let mut said = std::collections::HashSet::new();
    notes.retain(|n: &String| said.insert(n.clone()));
    let get = |names: &[&str]| names.iter().find_map(|n| about.get(*n)).cloned().unwrap_or_default();
    let factor = |names: &[&str]| number(&get(names), point).filter(|v| *v > 0.0 && *v != 1.0);
    let (day, hour) = (get(&["injection date", "date acquired", "acquired", "analyzed"]), get(&["injection time"]));
    Ok(Read {
        format,
        sample: get(&["sample name", "samplename", "injection name", "injection", "sample"]),
        acquired: format!("{day} {hour}").trim().to_string(),
        operator: get(&["operator name", "operator"]),
        method: get(&["instrument method", "instrumentmethodname", "method file", "method"]),
        signals,
        spectra: all_spectra,
        notes,
        hints: Hints {
            role: role(&get(if format == "Chromeleon text" { &["type"] } else { &["sample type", "sampletype"] })),
            dilution: factor(&["dilution factor", "dilution"]),
            weight: factor(&["weight"]).filter(|_| format == "Chromeleon text"),
        },
        ..Read::default()
    })
}

/// How many of these make a minute when the file does not say, and a note that it was a guess. A
/// detector that takes a point every ten seconds or more would miss whole peaks, and few runs last
/// six hours, so such a file must be in seconds.
fn guess(from: f64, to: f64, n: usize, notes: &mut Vec<String>) -> f64 {
    let step = (to - from) / (n.max(2) - 1) as f64;
    let per = if step > 0.16 || step > 0.02 && to > 360.0 { 60.0 } else { 1.0 };
    notes.push(format!("The file does not say whether its times are in minutes or seconds. They were read as {}, so the run lasts {:.1} min.", if per == 60.0 { "seconds" } else { "minutes" }, (to - from) / per));
    per
}

/// What a first column counts, when its heading says it is something else than time.
fn not_time(label: &str) -> Option<&'static str> {
    let l = label.to_lowercase();
    let word = |w: &str| l.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    if l.contains("wavelength") || l.contains("wellenl") || l.contains("longueur d") || l.contains("longitud de onda") || word("nm") || word("lambda") {
        Some("a wavelength")
    } else if l.contains("m/z") {
        Some("a mass")
    } else if l.contains("wavenumber") || l.contains("cm-1") || l.contains("ppm") {
        Some("a place in a spectrum")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_their_size() {
        for (s, point, want) in [
            ("1,234.50", '.', Some(1234.5)), ("905,000", '.', Some(905_000.0)), ("-1,234,567.8", '.', Some(-1_234_567.8)), ("1.234,5", ',', Some(1234.5)),
            ("0,016667", ',', Some(0.016667)), ("0,016667", '.', None), ("0,500", '.', None), ("12,34", '.', None), ("1234,567", '.', None), ("1,234,56", '.', None),
            ("1'234.5", '.', Some(1234.5)), ("1\u{a0}234,5", ',', Some(1234.5)), ("1.5e-3", '.', Some(0.0015)), ("inf", '.', None), ("NaN", '.', None), ("n.a.", '.', None), ("", '.', None), (",", '.', None), ("-", ',', None),
        ] {
            assert_eq!(number(s, point), want, "{s} with {point}");
        }
        assert_eq!(clock("1:30", '.'), Some(1.5));
        assert_eq!(clock("1:00:30", '.'), Some(60.5));
        assert_eq!(cells("1,\"2,345.6\",x", ','), ["1", "2,345.6", "x"]);
    }

    #[test]
    fn a_heading_gives_name_and_unit() {
        for (s, want) in [("Signal (mAU)", Some(("Signal", "mAU"))), ("Signal/mAU", Some(("Signal", "mAU"))), ("Signal, mAU", Some(("Signal", "mAU"))), ("UV 254/280", None), ("Channel 1, front", None), ("mAU", None), ("(mAU)", None)] {
            assert_eq!(name_and_unit(s), want, "{s}");
        }
    }

    #[test]
    fn units_of_time_are_found_however_they_are_written() {
        for (s, want) in [("Time (min)", Some(1.0)), ("R.Time (min)", Some(1.0)), ("Time, s", Some(60.0)), ("Time/s", Some(60.0)), ("time_s", Some(60.0)), ("Time (msec)", Some(60_000.0)), ("X(Minutes)", Some(1.0)), ("Time", None), ("Signal", None)] {
            assert_eq!(per_minute(s), want, "{s}");
        }
    }
}
