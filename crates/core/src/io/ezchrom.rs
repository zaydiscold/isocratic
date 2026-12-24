//! The text EZChrom writes (.asc): a head of named lines, then the counts of every channel, one per
//! line, one channel after the other.
use super::{listed, Read, ReadError};
use crate::model::Signal;

/// Reads it, or gives nothing when the text is something else.
pub fn read(text: &str) -> Option<Result<Read, ReadError>> {
    let mut lines = text.lines();
    let mut head: Vec<(String, Vec<&str>)> = vec![];
    let mut first = None;
    for l in lines.by_ref().take(60) {
        if l.trim().parse::<f64>().is_ok() {
            first = Some(l);
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            head.push((k.trim().to_lowercase(), v.split('\t').map(str::trim).filter(|c| !c.is_empty()).collect()));
        }
    }
    let get = |name: &str| head.iter().find(|h| h.0 == name).map(|h| h.1.as_slice());
    let (rate, points) = (get("sampling rate")?, get("total data points")?);
    Some(channels(&get, rate, points, first.into_iter().chain(lines)))
}

fn channels<'a>(get: &dyn Fn(&str) -> Option<&'a [&'a str]>, rate: &[&str], points: &[&str], lines: impl Iterator<Item = &'a str>) -> Result<Read, ReadError> {
    let damaged = |s: String| ReadError::Damaged(s);
    let whole = |name: &str| get(name).map(|v| v.join(" ")).unwrap_or_default();
    let mut out = Read { format: "EZChrom text", sample: whole("sample id"), acquired: whole("acquisition date and time"), operator: whole("user name"), method: whole("method"), ..Read::default() };
    out.method = out.method.rsplit('\\').next().unwrap_or("").to_string();
    let n: Vec<usize> = points.iter().map_while(|p| p.parse().ok()).collect();
    let mut values = vec![];
    for (i, l) in lines.map(str::trim).filter(|l| !l.is_empty()).enumerate() {
        values.push(l.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| damaged(format!("point {} is not a number", i + 1)))?);
    }
    let all = n.iter().try_fold(0usize, |a, b| a.checked_add(*b));
    if all != Some(values.len()) || n.is_empty() {
        return Err(damaged(format!("the head of the file announces {} points, and {} are there", all.unwrap_or(0), values.len())));
    }
    let hertz = rate.last().is_some_and(|u| u.eq_ignore_ascii_case("hz"));
    let (mut from, mut empty) = (0, vec![]);
    for (k, n) in n.iter().enumerate() {
        let part = &values[from..from + n];
        from += n;
        let of = |name: &str| get(name).and_then(|v| v.get(k)).copied();
        let name = format!("Channel {}", k + 1);
        if part.len() < 30 || part.iter().all(|v| *v == part[0]) {
            empty.push(name);
            continue;
        }
        let every = rate.get(k).and_then(|r| r.parse::<f64>().ok()).filter(|r| hertz && *r > 0.0 && r.is_finite()).ok_or_else(|| damaged(format!("{name} has no sampling rate")))?;
        let times = of("y axis multiplier").map_or(Some(1.0), |m| m.parse::<f64>().ok()).filter(|m| *m != 0.0 && m.is_finite()).ok_or_else(|| damaged(format!("{name} has no usable scale")))?;
        let units = match of("y axis title").unwrap_or("units") { "mVolts" => "mV", "uVolts" => "uV", "Volts" => "V", u => u };
        out.signals.push(Signal { name, units: units.into(), step_min: 1.0 / every / 60.0, values: part.iter().map(|v| v * times).collect(), ..Signal::default() });
    }
    if out.signals.is_empty() {
        return Err(ReadError::NotThisFormat("no channel of this EZChrom export holds a trace. Each is empty, very short or one flat line".into()));
    }
    if !empty.is_empty() {
        out.notes.push(format!("Empty and left out: {}.", listed(&empty)));
    }
    Ok(out)
}
