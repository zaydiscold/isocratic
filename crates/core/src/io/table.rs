//! Plain text traces: time in the first column, one or more signals after it.
use super::ReadError;
use crate::model::Signal;

fn number(s: &str, comma: bool) -> Option<f64> {
    let s = s.trim().trim_matches('"');
    let v = if comma { s.replace(',', ".") } else { s.to_string() };
    v.parse().ok().filter(|v: &f64| v.is_finite())
}

pub fn read_table(b: &[u8]) -> Result<Vec<Signal>, ReadError> {
    let text = super::chemstation_report::decode(b);
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim().is_empty()).collect();
    let mut best: Option<(char, bool, usize, usize, usize)> = None;
    // Take the separator that gives the longest unbroken block of numbers.
    for (sep, comma) in [('\t', false), (';', true), (',', false), (';', false), ('\t', true), (' ', false)] {
        let width = |l: &str| {
            let f: Vec<&str> = if sep == ' ' { l.split_whitespace().collect() } else { l.split(sep).collect() };
            (f.len() >= 2 && f.iter().take(2).all(|c| number(c, comma).is_some())).then_some(f.len())
        };
        let (mut i, n) = (0, lines.len());
        while i < n {
            let Some(w) = width(lines[i]) else {
                i += 1;
                continue;
            };
            let from = i;
            while i < n && width(lines[i]).is_some() {
                i += 1;
            }
            if best.map_or(true, |b| i - from > b.3 - b.2) {
                best = Some((sep, comma, from, i, w));
            }
        }
    }
    let (sep, comma, from, to, width) = best.filter(|b| b.3 - b.2 >= 10).ok_or_else(|| ReadError::NotThisFormat("no columns of time and signal found".into()))?;
    let cells = |l: &str| -> Vec<String> {
        if sep == ' ' { l.split_whitespace().map(String::from).collect() } else { l.split(sep).map(|c| c.trim().trim_matches('"').to_string()).collect() }
    };
    let head = if from > 0 { cells(lines[from - 1]) } else { vec![] };
    let rows: Vec<Vec<Option<f64>>> = lines[from..to].iter().map(|l| cells(l).iter().map(|c| number(c, comma)).collect()).collect();
    let time: Vec<f64> = rows.iter().filter_map(|r| r[0]).collect();
    if time.windows(2).any(|w| w[1] <= w[0]) {
        return Err(ReadError::Damaged("the time column does not keep increasing".into()));
    }
    let label = head.first().map(|h| h.to_lowercase()).unwrap_or_default();
    let per = if label.contains("sec") || label.contains("(s)") || label.contains("[s]") { 60.0 } else { 1.0 };
    let n = time.len();
    let step = (time[n - 1] - time[0]) / (n - 1) as f64;
    let mut out = vec![];
    for c in 1..width {
        let y: Vec<f64> = rows.iter().filter_map(|r| r.get(c).copied().flatten()).collect();
        if y.len() != n {
            continue;
        }
        // Uneven times are drawn onto an even grid so areas stay right.
        let mut k = 0;
        let values = (0..n)
            .map(|i| {
                let t = time[0] + step * i as f64;
                while k + 2 < n && time[k + 1] < t {
                    k += 1;
                }
                y[k] + (y[k + 1] - y[k]) * ((t - time[k]) / (time[k + 1] - time[k])).clamp(0.0, 1.0)
            })
            .collect();
        let name = head.get(c).filter(|h| !h.is_empty()).cloned().unwrap_or_else(|| format!("Signal {c}"));
        let units = name.split(['(', '[']).nth(1).map(|u| u.trim_end_matches([')', ']']).to_string()).unwrap_or_else(|| "units".into());
        out.push(Signal { name, units, start_min: time[0] / per, step_min: step / per, values });
    }
    if out.is_empty() {
        return Err(ReadError::Damaged("no signal column is complete".into()));
    }
    Ok(out)
}
