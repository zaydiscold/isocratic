//! Runs from ÄKTA systems, as UNICORN 6 and 7 export them: the result archive (.zip) and the text
//! table. Both count along the run in millilitres. Everything is given from the injection on, which
//! is how UNICORN shows it, so what the system did before the injection has negative volumes.
use super::{along, le, listed, redrawn, xml, zip::Zip, Read, ReadError};
use crate::model::{Mark, Signal, VendorPeak};

/// The most that all members of one result may unpack to.
const ROOM: usize = 512 << 20;

/// People repack these files, so folders, "Copy of" and an added ".zip" are taken off a name.
fn plain(name: &str) -> &str {
    let n = name.rsplit(['/', '\\']).next().unwrap_or("");
    let n = n.strip_prefix("Copy of ").unwrap_or(n);
    n.len().checked_sub(4).filter(|i| n.is_char_boundary(*i) && n[*i..].eq_ignore_ascii_case(".zip")).map_or(n, |i| &n[..i])
}

fn is_chromatogram(name: &str) -> bool {
    let n = plain(name).to_lowercase();
    n.strip_prefix("chrom.").and_then(|r| r.strip_suffix(".xml")).is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

pub fn is_result(z: &Zip) -> bool {
    z.parts.iter().any(|p| is_chromatogram(&p.name))
}

/// The numbers of one curve: a Microsoft binary record of a 32-bit float array.
fn floats(b: &[u8]) -> Result<Vec<f64>, String> {
    let count = le(b, 22, 4).filter(|_| b[17] == 0x0F && b[26] == 0x0B).ok_or("it is not laid out as expected")?;
    let held = (b.len() - 27) / 4;
    if count > held {
        return Err(format!("{count} points announced, {held} there"));
    }
    Ok(b[27..27 + 4 * count].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect())
}

/// Volumes and values of a curve, from the archive that holds them. The volumes can be missing.
fn points(b: &[u8], room: &mut usize) -> Result<(Option<Vec<f64>>, Vec<f64>), String> {
    let z = Zip::read_padded(b).map_err(|_| "its archive is incomplete")?;
    let mut get = |end: &str| z.parts.iter().find(|p| p.ends(end)).map(|p| p.unpack(room).map_err(|e| e.to_string()).and_then(|v| floats(&v))).transpose();
    let y = get(".Amplitudes")?.ok_or("it holds no values")?;
    Ok((get(".Volumes")?, y))
}

/// Which curve a person wants to see first: a UV trace that saw something, at 280 nm if there is one.
/// One that UNICORN computed from another comes after those.
fn rank(s: &Signal, own: bool) -> usize {
    let name = s.name.to_uppercase();
    let light = name.split_whitespace().any(|w| w == "UV" || w.starts_with("UV") && !w.contains('_') || w.starts_with("UV_") || w.starts_with("UV1_") || w.starts_with("UV2_") || w.starts_with("UV3_")) && s.units.to_uppercase().ends_with("AU");
    let live = s.values.iter().any(|v| *v != s.values[0]);
    match () {
        _ if !(light && live) => 3,
        _ if !own => 2,
        _ if name.contains("280") => 0,
        _ => 1,
    }
}

/// UNICORN's own peaks. Retentions already count from the injection.
fn peaks(table: &str) -> Vec<VendorPeak> {
    let own_line = xml::each(table, "BaseLine").next().is_some();
    let side = |k: Option<String>| if k.is_some_and(|k| k.eq_ignore_ascii_case("DropLine")) { 'V' } else { 'B' };
    xml::each(table, "Peak").enumerate().filter_map(|(i, p)| {
        let num = |t: &str| xml::number(p, t);
        let ends = num("StartPeakRetention").zip(num("EndPeakRetention")).filter(|(a, b)| b > a);
        Some(VendorPeak {
            number: i as u32 + 1,
            retention_min: num("MaxPeakRetention")?,
            kind: [side(xml::text(p, "StartPeakLimitType")), side(xml::text(p, "EndPeakLimitType"))].iter().collect(),
            width_min: num("WidthAtHalfHeight").unwrap_or(0.0),
            area: num("Area")?,
            height: num("Height").unwrap_or(0.0),
            area_percent: num("PercentOfTotalPeakArea").unwrap_or(0.0),
            // Without a baseline curve UNICORN measures down to zero. With one, its shape is not in the table.
            baseline: ends.filter(|_| !own_line).map(|(a, b)| [[a, 0.0], [b, 0.0]]),
        })
    }).collect()
}

pub fn read_zip(z: &Zip) -> Result<Read, ReadError> {
    let mut room = ROOM;
    // Most chromatograms are called Chrom.1, Chrom.2. A person or a method can name one otherwise.
    let mut charts = vec![];
    for p in z.parts.iter().filter(|p| plain(&p.name).to_lowercase().ends_with(".xml")) {
        let x = xml::decode(&p.unpack(&mut room)?);
        if x.contains("<Curve ") {
            charts.push((p.name.as_str(), x));
        }
    }
    charts.sort_by_key(|c| (!is_chromatogram(c.0), plain(c.0).len(), plain(c.0).to_lowercase()));
    let (mut out, mut bad, mut short, mut uneven) = (Read { format: "UNICORN result", ..Read::default() }, vec![], vec![], false);
    let mut signals: Vec<(usize, Signal)> = vec![];
    for (file, x) in &charts {
        let title = plain(file);
        let title = &title[..title.len() - 4];
        let events = |kind: &str| -> Vec<(f64, String)> {
            xml::each(x, "EventCurve").filter(|e| xml::attribute(e, "EventCurveType").as_deref() == Some(kind)).flat_map(|e| xml::each(e, "Event")).filter_map(|e| Some((xml::number(e, "EventVolume")?, xml::text(e, "EventText").unwrap_or_default()))).collect()
        };
        let injections = events("Injection");
        let zero = injections.first().map_or(0.0, |i| i.0);
        if injections.is_empty() {
            out.notes.push(format!("{title} has no injection mark. Its volumes count from the start of the method."));
        } else if *file == charts[0].0 {
            out.notes.push(format!("Volumes count from the injection, as UNICORN shows them. The system had already pumped {zero:.3} ml by then, and that part has negative volumes."));
        }
        if injections.len() > 1 {
            out.notes.push(format!("{title} holds {} injections. Volumes count from the first.", injections.len()));
        }
        if out.marks.is_empty() {
            out.marks.extend(injections.iter().map(|(v, t)| Mark { at: v - zero, kind: "injection".into(), text: t.clone() }));
            out.marks.extend(events("Fraction").into_iter().map(|(v, text)| Mark { at: v - zero, kind: "fraction".into(), text }));
        }
        if out.method.is_empty() {
            let log = events("Logbook").into_iter().map(|e| e.1).find(|t| t.contains(" Method: "));
            let method = log.as_deref().and_then(|t| t.split_once(" Method: ")).map(|(_, m)| m.split(" Result: ").next().unwrap_or(m).trim().to_string());
            out.method = method.unwrap_or_default();
        }
        let tables: Vec<(String, Vec<VendorPeak>)> = xml::each(x, "PeakTable").filter_map(|t| Some((xml::text(xml::each(t, "DataCurve").next()?, "CurveNumber")?, peaks(t)))).collect();
        for c in xml::each(x, "Curve") {
            // A curve names its injection curve first, which has a number of its own.
            let own = match xml::each(c, "InjectionEventCurve").next() {
                Some(i) => c.replacen(i, "", 1),
                None => c.to_string(),
            };
            let get = |t: &str| xml::text(&own, t);
            let mut name = get("Name").unwrap_or_else(|| "Curve".into());
            if charts.len() > 1 {
                name = format!("{title} {name}");
            }
            if out.acquired.is_empty() {
                out.acquired = get("MethodStartTime").or_else(|| get("ChromatogramStartTime")).unwrap_or_default();
            }
            let Some(file) = get("BinaryCurvePointsFileName") else { continue };
            let member = z.parts.iter().find(|p| plain(&p.name) == plain(&file));
            let got = member.ok_or_else(|| "it is not in the file".to_string()).and_then(|m| m.unpack(&mut room).map_err(|e| e.to_string())).and_then(|b| points(&b, &mut room));
            let (volumes, y) = match got {
                Ok(v) => v,
                Err(why) => {
                    bad.push(format!("{name} ({why})"));
                    continue;
                }
            };
            let by_volume = get("IsoChroneType").is_some_and(|t| t.eq_ignore_ascii_case("Volume"));
            let x: Vec<f64> = match (volumes, xml::number(&own, "DistanceToStartPoint").zip(xml::number(&own, "DistanceBetweenPoints"))) {
                (Some(v), _) if v.len() == y.len() => v,
                (None, Some((start, step))) if by_volume && step > 0.0 => (0..y.len()).map(|i| start + i as f64 * step).collect(),
                (Some(v), _) => {
                    bad.push(format!("{name} ({} volumes for {} values)", v.len(), y.len()));
                    continue;
                }
                _ => {
                    bad.push(format!("{name} (no volumes)"));
                    continue;
                }
            };
            if y.len() < 30 {
                short.push(name);
                continue;
            }
            let x: Vec<f64> = x.iter().map(|v| v - zero).collect();
            match along(&x, y) {
                Ok((mut s, drawn)) => {
                    uneven |= drawn;
                    (s.name, s.units, s.axis) = (name, get("AmplitudeUnit").unwrap_or_default(), Some("ml".into()));
                    s.vendor = tables.iter().find(|t| Some(&t.0) == get("CurveNumber").as_ref()).map(|t| t.1.clone()).unwrap_or_default();
                    signals.push((rank(&s, get("IsOriginalData").as_deref() != Some("false")), s));
                }
                Err(_) => bad.push(format!("{name} (its volumes do not keep increasing)")),
            }
        }
    }
    if signals.is_empty() {
        return Err(if bad.is_empty() { ReadError::NotThisFormat("this UNICORN result holds no curves".into()) } else { super::none_read("no curve in this UNICORN result can be read", &bad, "In UNICORN, export its curves as text and open that") });
    }
    signals.sort_by_key(|s| s.0);
    match signals[0].0 {
        2 => out.notes.push(format!("No UV curve as the detector recorded it can be shown. The first one here, {}, was computed by UNICORN.", signals[0].1.name)),
        3 => out.notes.push(format!("No UV curve in this file can be shown, so it starts on {}.", signals[0].1.name)),
        _ => {}
    }
    out.signals = signals.into_iter().map(|s| s.1).collect();
    if !bad.is_empty() {
        out.notes.insert(0, format!("Damaged in the file and left out: {}.", listed(&bad)));
    }
    if !short.is_empty() {
        out.notes.push(format!("Too short to be a trace and left out: {}.", listed(&short)));
    }
    if uneven {
        out.notes.push(redrawn(&out.signals[0]));
    }
    if let Some(p) = z.parts.iter().find(|p| plain(&p.name).eq_ignore_ascii_case("Result.xml")) {
        out.sample = xml::text(&xml::decode(&p.unpack(&mut room)?), "Name").unwrap_or_default();
    }
    Ok(out)
}

/// The axis a heading such as "ml" names. Minutes are the usual case and have none.
fn axis(unit: &str) -> Option<Option<String>> {
    match unit.to_lowercase().as_str() {
        "ml" => Some(Some("ml".into())),
        "cv" => Some(Some("CV".into())),
        "min" => Some(None),
        _ => None,
    }
}

/// The line of units in a UNICORN text table: every curve has two columns, its own volumes and its
/// values, and its name stands above the first of them.
fn heading(rows: &[Vec<&str>]) -> Option<usize> {
    (1..rows.len().min(4)).find(|&i| {
        let (units, names) = (&rows[i], &rows[i - 1]);
        units.len() >= 2 && units.iter().step_by(2).all(|u| u.is_empty() || axis(u).is_some()) && axis(units[0]).is_some()
            && !names[0].is_empty() && names.iter().skip(1).step_by(2).all(|n| n.is_empty())
    })
}

/// Reads the text table, or gives nothing when the text is something else.
pub fn read_text(text: &str) -> Option<Result<Read, ReadError>> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let (sep, at) = ['\t', ';', ','].into_iter().find_map(|sep| {
        let top: Vec<Vec<&str>> = lines.iter().take(4).map(|l| super::table::cells(l, sep)).collect();
        heading(&top).map(|at| (sep, at))
    })?;
    Some(columns(&lines, sep, at))
}

fn columns(lines: &[&str], sep: char, at: usize) -> Result<Read, ReadError> {
    use super::table::{cells, number};
    let (names, units, charts) = (cells(lines[at - 1], sep), cells(lines[at], sep), at.checked_sub(2).map(|i| cells(lines[i], sep)).unwrap_or_default());
    let several = charts.iter().step_by(2).any(|c| !c.is_empty() && *c != charts[0]);
    let wide = units.len();
    let mut found: Vec<(Vec<f64>, Vec<&str>)> = vec![Default::default(); wide.div_ceil(2)];
    // Volumes are printed with their decimals, so a comma in one marks them.
    let point = if sep != ',' && lines[at + 1..].iter().take(200).flat_map(|l| cells(l, sep)).step_by(2).any(|c| c.contains(',') && !c.contains('.') && c.bytes().all(|b| b.is_ascii_digit() || b == b',' || b == b'-')) { ',' } else { '.' };
    for (i, l) in lines[at + 1..].iter().enumerate() {
        for (k, pair) in cells(l, sep).chunks(2).take(found.len()).enumerate() {
            if pair[0].is_empty() {
                continue;
            }
            let x = number(pair[0], point).ok_or_else(|| ReadError::NotThisFormat(format!("\"{}\" in line {} is not a number", pair[0].chars().take(40).collect::<String>(), at + 2 + i)))?;
            found[k].0.push(x);
            found[k].1.push(pair.get(1).copied().unwrap_or(""));
        }
    }
    let mut out = Read { format: "UNICORN text", ..Read::default() };
    let (mut signals, mut left, mut uneven): (Vec<(usize, Signal)>, Vec<String>, bool) = (vec![], vec![], false);
    for (k, (x, y)) in found.iter().enumerate() {
        let (base, unit) = (names.get(2 * k).copied().unwrap_or(""), units.get(2 * k + 1).copied().unwrap_or(""));
        let Some(axis) = axis(units[2 * k]).filter(|_| !x.is_empty()) else { continue };
        let word = unit.to_lowercase();
        if word == "injection" || word == "fraction" {
            let marks: Vec<Mark> = x.iter().zip(y).map(|(at, t)| Mark { at: *at, kind: word.clone(), text: t.to_string() }).collect();
            out.marks.extend(marks.into_iter().filter(|_| !several || charts.get(2 * k) == charts.first()));
            continue;
        }
        if word == "logbook" {
            if let Some((_, m)) = y.iter().find_map(|t| t.split_once(" Method: ")) {
                out.method = m.split(" Result: ").next().unwrap_or(m).trim().to_string();
            }
            continue;
        }
        let name = if several { format!("{} {base}", charts.get(2 * k).unwrap_or(&"")) } else { base.to_string() };
        let values: Vec<f64> = y.iter().map_while(|v| number(v, point)).collect();
        if values.len() < x.len() {
            left.push(format!("{name} (not all of it is numbers)"));
            continue;
        }
        match along(x, values) {
            Ok((mut s, drawn)) => {
                uneven |= drawn;
                (s.name, s.units, s.axis) = (name, unit.to_string(), axis);
                signals.push((rank(&s, !base.contains('@')), s));
            }
            Err(e) => left.push(format!("{name} ({})", e.to_string().trim_start_matches("damaged file: "))),
        }
    }
    if signals.is_empty() {
        return Err(if left.is_empty() { ReadError::NotThisFormat("this UNICORN table holds no curves".into()) } else { super::none_read("no curve in this UNICORN table can be read", &left, "Export its curves from UNICORN again") });
    }
    signals.sort_by_key(|s| s.0);
    // One run has one axis. Curves on another are not mixed in.
    let first = signals[0].1.axis.clone();
    left.extend(signals.iter().filter(|s| s.1.axis != first).map(|s| format!("{} (measured in {}, not {})", s.1.name, s.1.along(), signals[0].1.along())));
    out.signals = signals.into_iter().map(|s| s.1).filter(|s| s.axis == first).collect();
    if !left.is_empty() {
        out.notes.push(format!("Left out: {}.", listed(&left)));
    }
    if uneven {
        out.notes.push(redrawn(&out.signals[0]));
    }
    Ok(out)
}
