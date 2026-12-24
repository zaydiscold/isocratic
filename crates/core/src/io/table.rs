//! Text traces: time in one column, one or more signals after it. Knows how the text exports of
//! LabSolutions, Chromeleon and Empower are laid out, and reads the sample details above the numbers.
//!
//! A text file says little about itself, so whatever had to be assumed, left out or filled in ends
//! up in `notes`, for the reader of the result to see.
use super::{trace, Read, ReadError};
use crate::model::{Hints, VendorPeak};
use std::collections::HashMap;

/// The number in one cell. The sign that does not mark decimals may only group thousands, so
/// "1,234.5" and "1.234,5" are read right and "0,5" is never taken for 5.
pub(super) fn number(s: &str, point: char) -> Option<f64> {
    let s = s.trim().trim_matches('"').trim();
    let groups = |c: char| matches!(c, '\'' | '\u{2019}' | '\u{a0}' | '\u{202f}') || c == if point == '.' { ',' } else { '.' };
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
        "min" | "mins" | "minute" | "minutes" => Some(1.0),
        "s" | "sec" | "secs" | "second" | "seconds" => Some(60.0),
        "ms" | "msec" | "msecs" | "millisecond" | "milliseconds" => Some(60_000.0),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(1.0 / 60.0),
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

/// Two columns with the signal first and the time second, the other way round. Only the heading can
/// tell, so without one nothing is turned.
fn turned(lines: &[&str]) -> Option<String> {
    let (at, sep) = lines.iter().take(60).enumerate().find_map(|(i, l)| {
        let sep = ['\t', ';', ','].into_iter().find(|s| {
            let c = cells(l, *s);
            c.len() == 2 && !is_time(c[0]) && is_time(c[1]) && clock(c[0], '.').is_none()
        })?;
        let row = cells(lines.get(i + 1)?, sep);
        (row.len() == 2 && row.iter().all(|c| ['.', ','].iter().any(|p| number(c, *p).is_some()))).then_some((i, sep))
    })?;
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        match cells(l, sep)[..] {
            [a, b] if i >= at => out.extend(["\"", b, "\"", sep.encode_utf8(&mut [0; 4]), "\"", a, "\"\n"]),
            _ => out.extend([l, "\n"]),
        }
    }
    Some(out)
}

/// Splits "Signal (mAU)", "Signal/mAU" or "Signal, mAU" into the name and its unit.
fn name_and_unit(title: &str) -> Option<(&str, &str)> {
    let known = |u: &str| matches!(u.to_lowercase().as_str(), "mau" | "au" | "uau" | "µau" | "v" | "mv" | "uv" | "µv" | "μv" | "nv" | "a" | "na" | "pa" | "fa" | "counts" | "cps" | "riu" | "nriu" | "uriu" | "µriu" | "lu" | "abs" | "%" | "ms" | "us/cm" | "µs/cm" | "ms/cm");
    let (n, u) = title.rsplit_once(['(', '[']).map(|(n, u)| (n, u.trim_end_matches([')', ']']))).or_else(|| title.rsplit_once(['/', ',']).filter(|(_, u)| known(u.trim())))?;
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
    label.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "time" | "rt" | "retention" | "min" | "minutes" | "sec" | "seconds"))
}

/// An unbroken run of lines that start with a time and hold at least one more cell. Lines from
/// `from` up to but not including `to`.
#[derive(Clone, Copy)]
struct Block {
    from: usize,
    to: usize,
}

fn blocks(lines: &[&str], sep: char, point: char) -> Vec<Block> {
    let (mut out, mut from, mut last) = (vec![], None, f64::MAX);
    for i in 0..=lines.len() {
        let c = lines.get(i).map(|l| cells(l, sep)).unwrap_or_default();
        let t = c.first().filter(|_| c.len() >= 2).and_then(|t| clock(t, point));
        // Time that starts over is the next run in the same file.
        let anew = t.is_some_and(|t| t < last / 2.0);
        if let Some(f) = from.filter(|_| t.is_none() || anew) {
            if i - f >= 10 {
                out.push(Block { from: f, to: i });
            }
            from = None;
        }
        if let Some(t) = t {
            from.get_or_insert(i);
            last = t;
        } else {
            last = f64::MIN;
        }
    }
    out
}

/// How well a separator and a decimal sign explain these lines: rows whose time goes up, then
/// cells that are numbers.
fn score(lines: &[&str], sep: char, point: char) -> (usize, usize) {
    let (mut up, mut full, mut last) = (0, 0, f64::MAX);
    for l in lines {
        let c = cells(l, sep);
        let t = c.first().filter(|_| c.len() >= 2).and_then(|t| clock(t, point));
        let values = c.iter().skip(1).filter(|v| number(v, point).is_some()).count();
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

fn layout(lines: &[&str]) -> Result<(char, char), ReadError> {
    // The middle of a long file is as good as all of it.
    let mid = lines.len() / 2;
    let sample = &lines[mid.saturating_sub(1500)..(mid + 1500).min(lines.len())];
    let best = |lines: &[&str]| {
        let mut best = ((0, 0), ' ', '.');
        for sep in SEPARATORS {
            for point in ['.', ','] {
                let s = score(lines, sep, point);
                if s > best.0 {
                    best = (s, sep, point);
                }
            }
        }
        best
    };
    let mut found = best(sample);
    if found.0 .0 < 9 {
        found = best(lines);
    }
    let (_, sep, point) = found;
    if found.0 .0 < 9 {
        return Err(ReadError::NotThisFormat("no columns of time and signal found".into()));
    }
    // "1,234" can be a thousand or a little over one. Something else in the file has to tell.
    if point == '.' && score(lines, sep, '.') == score(lines, sep, ',') {
        if let Some(odd) = lines.iter().flat_map(|l| cells(l, sep)).find(|c| c.contains(',') && number(c, '.').is_some()) {
            return Err(ReadError::NotThisFormat(format!("\"{odd}\" could mean {} or {}, and nothing else in the file tells which. Export it again without thousands separators", number(odd, '.').unwrap_or(0.0), number(odd, ',').unwrap_or(0.0))));
        }
    }
    Ok((sep, point))
}

/// What vendor software calls the kinds of sample, in our words.
pub fn role(word: &str) -> Option<String> {
    let w = word.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|x| w.contains(x));
    let r = if has(&["blank", "matrix"]) { "blank" } else if has(&["check", "control", "qc"]) { "check" } else if has(&["standard", "cal"]) { "standard" } else if has(&["unknown", "sample"]) { "sample" } else { return None };
    Some(r.into())
}

pub fn read_table(b: &[u8], unit: Option<&str>) -> Result<Read, ReadError> {
    // Empower ends its lines the way old Macs did.
    let text = super::chemstation_report::decode(b).replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim_start_matches('\u{feff}');
    if let Some(run) = super::unicorn::read_text(text).or_else(|| super::ezchrom::read(text)) {
        return run;
    }
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if let Some(what) = not_a_trace(&lines) {
        return Err(ReadError::NotThisFormat(what.into()));
    }
    if let Some(t) = turned(&lines) {
        return read_table(t.as_bytes(), unit);
    }
    let (sep, point) = layout(&lines)?;
    let mut found = blocks(&lines, sep, point);
    if found.is_empty() {
        return Err(ReadError::Damaged("the time column does not keep increasing".into()));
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
    if lines[0].trim() == "[Header]" && about.contains_key("application name") {
        // LabSolutions writes one section per detector, and others for pressure and temperature.
        format = "LabSolutions text";
        let section = |b: &Block| lines[..b.from].iter().rposition(|l| l.starts_with('['));
        found.retain(|b| section(b).is_some_and(|i| lines[i].to_lowercase().contains("chromatogram")));
        if found.is_empty() {
            return Err(ReadError::NotThisFormat("this LabSolutions export has no chromatogram section. Tick LC Chromatogram or Chromatogram when exporting".into()));
        }
    } else {
        // Anything shorter beside the trace is a peak table, notes, or another run.
        let longest = *found.iter().rev().max_by_key(|b| b.to - b.from).ok_or_else(|| ReadError::NotThisFormat("no trace found".into()))?;
        if let Some(o) = found.iter().filter(|b| b.from != longest.from && b.to - b.from >= 50).max_by_key(|b| b.to - b.from) {
            notes.push(format!("This file holds a second table of {} rows that was not read. Put each run in a file of its own.", o.to - o.from));
        }
        found = vec![longest];
        // Its headings stand alone on a line, so they are not among the facts.
        let heading = |l: &&str| matches!(cells(l, sep)[0].trim_end_matches(':').to_lowercase().as_str(), "generating data system" | "data vault" | "injection information" | "raw data");
        if lines[..found[0].from].iter().any(heading) {
            format = "Chromeleon text";
        }
        // Empower puts the names on one line and their values on the next.
        let (names, values) = (cells(lines[0], sep), lines.get(1).map(|l| cells(l, sep)).unwrap_or_default());
        if names.iter().any(|n| n.replace(' ', "").eq_ignore_ascii_case("samplename")) && names.len() == values.len() {
            format = "Empower text";
            about.extend(names.iter().zip(&values).map(|(n, v)| (n.to_lowercase().replace(' ', ""), v.to_string())));
        }
    }

    // Some versions of LabSolutions write the diode-array wavelengths in thousandths of a mAU and call
    // them mAU. No detector reaches 10,000 mAU, so a value above that gives it away.
    let diodes: Vec<&Block> = if format == "LabSolutions text" { found.iter().filter(|b| lines[..b.from].iter().rposition(|l| l.starts_with('[')).is_some_and(|i| lines[i].starts_with(DIODES) && lines[i..b.from].iter().any(|l| cells(l, sep)[..] == ["Intensity Units", "mAU"]) && lines[i..b.from].iter().any(|l| cells(l, sep)[..] == ["Intensity Multiplier", "1"]))).collect() } else { vec![] };
    let largest = |b: &&Block| lines[b.from..b.to].iter().filter_map(|l| number(cells(l, sep).get(1)?, point)).fold(0.0f64, |m, v| m.max(v.abs()));
    let micro = diodes.iter().map(largest).any(|v| v > 10_000.0);
    if micro {
        notes.push("LabSolutions wrote the diode-array wavelengths a thousand times too large for the unit it gives, mAU. They were divided by 1000.".into());
    } else if diodes.iter().any(|b| largest(b) > 0.0 && lines[b.from..b.to].iter().all(|l| !cells(l, sep).get(1).is_some_and(|c| c.contains(point)))) {
        notes.push("Check the size of the diode-array wavelengths. They hold only whole numbers, and some versions of LabSolutions write them a thousand times too large.".into());
    }

    let mut signals = vec![];
    for b in &found {
        let top = lines[..b.from].iter().rposition(|l| l.starts_with('[')).filter(|_| format == "LabSolutions text");
        let near = top.map(|i| facts(i, b.from)).unwrap_or_default();
        let mut times = near.get("intensity multiplier").and_then(|m| number(m, point).or_else(|| number(m, '.'))).filter(|m| *m > 0.0).unwrap_or(1.0);
        let rows: Vec<Vec<&str>> = lines[b.from..b.to].iter().map(|l| cells(l, sep)).collect();
        let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
        if micro && times == 1.0 && top.is_some_and(|i| lines[i].starts_with(DIODES)) {
            times = 0.001;
        }

        // The heading, and a line of units under it when there is one.
        let line = |up: usize| b.from.checked_sub(up).filter(|_| format != "Empower text").map(|i| cells(lines[i], sep)).filter(|h| h.len() >= 2 && clock(h[0], point).is_none()).unwrap_or_default();
        let (mut head, mut under) = (line(1), vec![]);
        if head.iter().any(|h| (per_minute(h).is_some() || volume(h).is_some()) && !h.contains(['(', '['])) && !head.iter().any(|h| ["time", "volume"].iter().any(|w| h.to_lowercase().contains(w))) && line(2).len() == head.len() {
            (under, head) = (head, line(2));
        }
        let label = |c: usize| head.get(c).copied().unwrap_or("");

        // The time is the first column, unless that one only counts the points.
        let column = |c: usize| rows.iter().map(|r| r.get(c).and_then(|v| clock(v, point))).collect::<Vec<Option<f64>>>();
        let counts = |t: &[Option<f64>]| t.iter().enumerate().all(|(i, v)| v.is_some_and(|v| v == i as f64 + t[0].unwrap_or(0.0)));
        let rises = |t: &[Option<f64>]| t.windows(2).all(|w| w[0].zip(w[1]).is_some_and(|(a, b)| b >= a)) && t[0] < t[t.len() - 1];
        let first = column(0);
        let mut at = 0;
        if wide > 2 && !is_time(label(0)) && counts(&first) && rises(&column(1)) && (is_time(label(1)) || label(1).is_empty() && !counts(&column(1))) {
            at = 1;
        }
        let mut time: Vec<f64> = if at == 0 { first } else { column(at) }.into_iter().flatten().collect();
        if time.len() != rows.len() {
            return Err(ReadError::Damaged("the time column has gaps".into()));
        }

        // Say minutes or seconds only when the file does. A detector that takes a point every ten
        // seconds or more would miss whole peaks, so such a file must be in seconds.
        let clocked = rows[0].get(at).is_some_and(|t| t.contains(':'));
        let step = (time[time.len() - 1] - time[0]) / (time.len() - 1) as f64;
        let said = unit.and_then(per_minute).or(clocked.then_some(1.0)).or_else(|| under.get(at).and_then(|u| per_minute(u))).or_else(|| per_minute(label(at))).or((format == "Empower text").then_some(1.0));
        // Millilitres are no time at all.
        let axis = if said.is_some() { None } else { under.get(at).and_then(|u| volume(u)).or_else(|| volume(label(at))) };
        let per = said.unwrap_or(if step > 0.16 && axis.is_none() { 60.0 } else { 1.0 });
        if said.is_none() && axis.is_none() {
            notes.push(format!("The file does not say whether its times are in minutes or seconds. They were read as {}, so the run lasts {:.1} min.", if per == 60.0 { "seconds" } else { "minutes" }, (time[time.len() - 1] - time[0]) / per));
        }

        let mut columns: Vec<(usize, Vec<f64>, Vec<Option<f64>>)> = vec![];
        for c in at + 1..wide {
            // Some files give every signal its own time beside it.
            let own = column(c);
            let whole = own.iter().take_while(|v| v.is_some()).count();
            if c + 1 < wide && label(c).to_lowercase().starts_with("time") && whole > 10 && rises(&own[..whole]) {
                time = own.into_iter().flatten().collect();
                continue;
            }
            let y: Vec<Option<f64>> = rows.iter().map(|r| r.get(c).and_then(|v| number(v, point))).collect();
            let Some((a, z)) = y.iter().position(Option::is_some).zip(y.iter().rposition(Option::is_some)) else { continue };
            let have = y.iter().flatten().count();
            if have < 10 || 2 * have < z - a {
                notes.push(format!("{} was left out. Only {have} of its {} rows hold a number.", if label(c).is_empty() { format!("Column {}", c + 1) } else { format!("\"{}\"", label(c)) }, rows.len()));
                continue;
            }
            let z = z.min(time.len() - 1);
            columns.push((c, time[a..=z].to_vec(), y[a..=z].to_vec()));
        }
        // Chromeleon lists the time since the last point beside the signal.
        if columns.len() > 1 {
            columns.retain(|(c, t, y)| {
                let named = label(*c).to_lowercase().starts_with("step");
                let gaps = t.windows(2).zip(&y[1..]).all(|(w, v)| v.is_some_and(|v| ((w[1] - w[0]) / per * 60.0 - v).abs() <= 0.02 * v.abs() + 0.011));
                !(named || gaps && y[1..].iter().flatten().any(|v| *v > 0.011))
            });
        }
        let one = columns.len() == 1;
        for (c, t, y) in columns {
            let title = Some(label(c)).filter(|h| !h.is_empty());
            let in_title = title.and_then(name_and_unit);
            let units = in_title.map(|(_, u)| u).or(under.get(c).copied()).filter(|u| !u.is_empty()).map(String::from);
            // "Value" and "Intensity" say nothing. The section or the channel does.
            let section = top.and_then(|i| lines[i].split_once('(')).map(|(_, n)| n.trim_end().trim_end_matches(']').trim_end_matches(')').to_string());
            let light = near.get("wavelength(nm)").filter(|w| number(w, point).is_some()).map(|w| format!(", {w} nm")).unwrap_or_default();
            let channel = about.get("channel").filter(|c| one && !c.is_empty()).cloned();
            let mut s = match y.iter().copied().collect::<Option<Vec<f64>>>().filter(|_| axis.is_some()) {
                Some(y) => {
                    let (mut s, uneven) = super::along(&t, y)?;
                    s.axis = axis.map(String::from);
                    if uneven {
                        notes.push(super::redrawn(&s));
                    }
                    s
                }
                None => trace(&t, &y, per)?,
            };
            s.axis = axis.map(String::from);
            s.vendor = section.as_ref().map(|n| peak_table(&lines, sep, point, n, times)).unwrap_or_default();
            s.name = section.map(|s| s + &light).or(channel).or(in_title.map(|(n, _)| n).or(title).map(String::from)).unwrap_or_else(|| if one { "Signal".into() } else { format!("Signal {}", c - at) });
            s.units = near.get("intensity units").cloned().or(units).or_else(|| about.get("signal unit").cloned()).unwrap_or_else(|| {
                // Empower gives no unit. Its absorbance detectors record absorbance units.
                let name = s.name.to_uppercase();
                let light = ["PDA", "TUV", "UV", "2487", "2489", "2996", "2998"].iter().any(|w| name.contains(w));
                if format == "Empower text" && light { "AU" } else { "units" }.into()
            });
            if times != 1.0 {
                s.values.iter_mut().for_each(|v| *v *= times);
            }
            signals.push(s);
        }
    }
    if signals.is_empty() {
        return Err(ReadError::Damaged("no signal column is complete".into()));
    }
    let mut said = std::collections::HashSet::new();
    notes.retain(|n: &String| said.insert(n.clone()));
    let get = |names: &[&str]| names.iter().find_map(|n| about.get(*n)).cloned().unwrap_or_default();
    let factor = |names: &[&str]| number(&get(names), point).filter(|v| *v > 0.0 && *v != 1.0);
    let (day, hour) = (get(&["injection date", "date acquired", "acquired"]), get(&["injection time"]));
    Ok(Read {
        format,
        sample: get(&["sample name", "samplename", "injection name", "injection", "sample"]),
        acquired: format!("{day} {hour}").trim().to_string(),
        operator: get(&["operator name", "operator"]),
        method: get(&["instrument method", "instrumentmethodname", "method file", "method"]),
        signals,
        notes,
        hints: Hints {
            role: role(&get(if format == "Chromeleon text" { &["type"] } else { &["sample type", "sampletype"] })),
            dilution: factor(&["dilution factor", "dilution"]),
            weight: factor(&["weight"]).filter(|_| format == "Chromeleon text"),
        },
        ..Read::default()
    })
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
