//! A picture of a run: above at full height, below only the bottom of it, where small peaks and
//! wrong baselines show. The same drawing becomes an SVG file with real letters, or a PNG with
//! letters drawn as outlines, so that it looks alike on a computer without fonts.
use crate::{brief::{amount_of, sig}, schema::meant, session::{broad, may_write, tidy, write_new, to_base64, Session}, tools};
use serde_json::{json, Value};
use std::{collections::HashMap, fmt::Write as _, sync::OnceLock};

const INK: &str = "#14181B";
const SOFT: &str = "#4F5A60";
const AXIS: &str = "#8A959B";
const GRID: &str = "#ECEFF0";
const PLAIN: &str = "#8C979D";
const WASH: &str = "#F1F4F4";
/// Baselines: found by itself, and drawn by hand.
const LINE: &str = "#1D4ED8";
const HAND: &str = "#C2410C";
/// The app's own colours for compounds on paper.
const COLOURS: [&str; 8] = ["#D1495B", "#0F82B8", "#B8397F", "#C2841A", "#0E9A93", "#B9591B", "#7A5BB4", "#2F9A62"];
/// How much of the height the lower panel shows.
const BOTTOM: f64 = 0.05;
/// Peaks listed beside a picture.
const LISTED: usize = 40;

// Letters ---------------------------------------------------------------

/// Outlines of the letters of Inter in two weights, 1000 units to the letter height.
/// See font/OFL.txt for its licence and scripts/glyphs.py for how the table was made.
fn letters() -> &'static HashMap<(u16, char), (f64, &'static str)> {
    static TABLE: OnceLock<HashMap<(u16, char), (f64, &'static str)>> = OnceLock::new();
    TABLE.get_or_init(|| include_str!("../font/inter.txt").lines().filter_map(|l| {
        let mut p = l.splitn(4, ' ');
        let (weight, code, wide) = (p.next()?.parse().ok()?, u32::from_str_radix(p.next()?, 16).ok()?, p.next()?.parse().ok()?);
        Some(((weight, char::from_u32(code)?), (wide, p.next().unwrap_or(""))))
    }).collect())
}
fn letter(weight: u16, c: char) -> (f64, &'static str) {
    let t = letters();
    // A letter outside the table is a box, so that nobody takes it for another. Where the picture is
    // an SVG, real letters stand there, and those of East Asia are as wide as they are high.
    t.get(&(weight, c)).copied().unwrap_or((if broad(c) { 1000.0 } else { 620.0 }, "M80 0V-700H540V0ZM130 -50H490V-650H130Z"))
}

/// A letter and a mark that make one letter of the table. File names on a Mac are often stored so.
fn joined() -> &'static HashMap<(char, char), char> {
    static TABLE: OnceLock<HashMap<(char, char), char>> = OnceLock::new();
    TABLE.get_or_init(|| include_str!("../font/marks.txt").lines().filter_map(|l| {
        let mut p = l.split(' ').map(|c| char::from_u32(u32::from_str_radix(c, 16).ok()?));
        let (whole, base, mark) = (p.next()??, p.next()??, p.next()??);
        Some(((base, mark), whole))
    }).collect())
}

fn writing(c: char) -> &'static str {
    match c as u32 {
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => "Japanese",
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7FF => "Korean",
        0x2E80..=0x303F | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF => "Chinese",
        0x0590..=0x05FF | 0xFB1D..=0xFB4F => "Hebrew",
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFC => "Arabic",
        0x0900..=0x097F => "Devanagari",
        0x0E00..=0x0E7F => "Thai",
        _ => "other",
    }
}

/// Text as a picture with drawn letters can show it, and whether anything had to be left out. In
/// place of letters it has no shapes for it says what they are. A row of empty boxes would look the
/// same for every name, and like a fault.
fn drawable(text: &str) -> (String, bool) {
    let mut chars: Vec<char> = vec![];
    for c in tidy(text).chars() {
        // Letters and digits in the wide form of East Asia are the same letters and digits.
        let c = match c { '\u{3000}' => ' ', '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c), c => c };
        match chars.last().and_then(|b| joined().get(&(*b, c))) { Some(whole) => *chars.last_mut().unwrap() = *whole, None => chars.push(c) }
    }
    let (mut out, mut held, mut lost) = (String::new(), 0, false);
    let mut run: Option<(&str, usize)> = None;
    for c in chars.into_iter().map(Some).chain([None]) {
        match (c, run) {
            (Some(c), _) if !letters().contains_key(&(400, c)) => {
                let w = writing(c);
                run = Some(run.map_or((w, 1), |(k, n)| (match (k, w) {
                    (a, b) if a == b => a,
                    // Both of these also write with Chinese characters.
                    ("Chinese", own @ ("Japanese" | "Korean")) | (own @ ("Japanese" | "Korean"), "Chinese") => own,
                    _ => "other",
                }, n + 1)));
                (held, lost) = (0, true);
            }
            (Some(' '), Some(_)) => held += 1,
            _ => {
                if let Some((w, n)) = run.take() {
                    let _ = write!(out, "[{n} {w} character{}]{}", if n == 1 { "" } else { "s" }, " ".repeat(held));
                    held = 0;
                }
                out.extend(c);
            }
        }
    }
    (out, lost)
}
fn wide(text: &str, size: f64, bold: bool) -> f64 {
    text.chars().map(|c| letter(if bold { 600 } else { 400 }, c).0).sum::<f64>() * size / 1000.0
}

pub fn escaped(text: &str) -> String {
    let mut out = String::new();
    for c in tidy(text).chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\u{FFFE}' | '\u{FFFF}' => out.push('\u{FFFD}'),
            c => out.push(c),
        }
    }
    out
}

/// Text no wider than there is room for.
fn cut(text: &str, size: f64, bold: bool, room: f64) -> String {
    if wide(text, size, bold) <= room {
        return text.into();
    }
    let mut t: String = text.chars().take(400).collect();
    while !t.is_empty() && wide(&t, size, bold) + wide("…", size, bold) > room {
        t.pop();
    }
    t + "…"
}

// The pen ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Side { Left, Middle, Right }

struct Pen {
    out: String,
    /// Letters as outlines, for a picture without fonts.
    outlines: bool,
}

impl Pen {
    /// A name from a file, as this pen can write it.
    fn name(&self, t: &str) -> String {
        if self.outlines { drawable(t).0 } else { t.into() }
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, t: &str, x: f64, y: f64, size: f64, bold: bool, side: Side, fill: &str, halo: bool) {
        let w = wide(t, size, bold);
        let left = x - match side { Side::Left => 0.0, Side::Middle => w / 2.0, Side::Right => w };
        let around = |k: f64| if halo { format!(" stroke=\"#fff\" stroke-width=\"{:.0}\" stroke-linejoin=\"round\" paint-order=\"stroke\"", 3.5 * k) } else { String::new() };
        if !self.outlines {
            let anchor = match side { Side::Left => "start", Side::Middle => "middle", Side::Right => "end" };
            let _ = write!(self.out, "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"{size}\" font-weight=\"{}\" text-anchor=\"{anchor}\" fill=\"{fill}\"{}>{}</text>", if bold { 600 } else { 400 }, around(1.0), escaped(t));
            return;
        }
        let k = size / 1000.0;
        // All halos first, or each would bite into the letter before it.
        for halo_only in if halo { &[true, false][..] } else { &[false] } {
            let mut at = left;
            for c in t.chars() {
                let (w, d) = letter(if bold { 600 } else { 400 }, c);
                if !d.is_empty() {
                    let _ = write!(self.out, "<path transform=\"translate({at:.2} {y:.2}) scale({k})\" d=\"{d}\" fill=\"{fill}\"{}/>", if *halo_only { around(1.0 / k) } else { String::new() });
                }
                at += w * k;
            }
        }
    }
    fn line(&mut self, a: (f64, f64), b: (f64, f64), colour: &str, thick: f64) {
        let _ = write!(self.out, "<path d=\"M{:.2} {:.2}L{:.2} {:.2}\" stroke=\"{colour}\" stroke-width=\"{thick}\"/>", a.0, a.1, b.0, b.1);
    }
    fn path(&mut self, points: &[(f64, f64)], how: &str) {
        if points.is_empty() { return }
        self.out.push_str("<path d=\"");
        for (i, p) in points.iter().enumerate() {
            let _ = write!(self.out, "{}{:.2} {:.2}", if i == 0 { 'M' } else { 'L' }, p.0, p.1);
        }
        let _ = write!(self.out, "\" {how}/>");
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: &str) {
        let _ = write!(self.out, "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{fill}\"/>", w.max(0.0), h.max(0.0));
    }
}

/// Round numbers for an axis.
fn ticks(lo: f64, hi: f64, count: f64) -> Vec<f64> {
    let raw = (hi - lo) / count.max(1.0);
    if raw.is_nan() || raw <= 0.0 { return vec![lo] }
    let unit = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * unit).find(|s| *s >= raw * 0.999).unwrap_or(raw);
    let first = (lo / step - 1e-9).ceil();
    (0..60).map(|k| (first + k as f64) * step).take_while(|v| *v <= hi + step * 1e-9).map(|v| if v.abs() < step * 1e-6 { 0.0 } else { v }).collect()
}
/// Their labels, all with as many places as the step needs.
fn labels(list: &[f64]) -> Vec<String> {
    let step = if list.len() > 1 { (list[1] - list[0]).abs() } else { list.first().map_or(1.0, |v| v.abs()) };
    if !(1e-5..1e7).contains(&step) {
        return list.iter().map(|v| if *v == 0.0 { "0".into() } else { format!("{v:.1e}") }).collect();
    }
    let places = (0..7).find(|p| { let k = 10f64.powi(*p); ((step * k).round() / k - step).abs() <= step * 1e-6 }).unwrap_or(7) as usize;
    list.iter().map(|v| {
        let s = format!("{v:.places$}");
        let (whole, rest) = s.split_once('.').map_or((s.as_str(), String::new()), |(a, b)| (a, format!(".{b}")));
        let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |d| ("-", d));
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 { out.push(',') }
            out.push(c);
        }
        format!("{sign}{out}{rest}")
    }).collect()
}

// What to draw ----------------------------------------------------------

struct Peak {
    /// Its place in the run, from 1.
    n: usize,
    name: Option<String>,
    colour: &'static str,
    top: (f64, f64),
    span: (f64, f64),
    under: Vec<(f64, f64)>,
    outline: Vec<(f64, f64)>,
    /// Which of its sides were cut from a neighbour.
    cut: (bool, bool),
    hand: bool,
}

pub struct Scene {
    title: String,
    about: String,
    units: String,
    axis: String,
    start: f64,
    step: f64,
    values: Vec<f64>,
    gaps: Vec<(f64, f64)>,
    /// Time outside this was left out by the method.
    searched: (f64, f64),
    peaks: Vec<Peak>,
    view: (f64, f64),
}

/// One panel: where it stands, and what range it shows.
struct Panel { x: f64, y: f64, w: f64, h: f64, t: (f64, f64), v: (f64, f64) }
impl Panel {
    fn at(&self, p: (f64, f64)) -> (f64, f64) {
        // Far outside the panel is far enough. Endless numbers would break the drawing.
        (self.x + (p.0 - self.t.0) / (self.t.1 - self.t.0) * self.w, (self.y + self.h - (p.1 - self.v.0) / (self.v.1 - self.v.0) * self.h).clamp(-20_000.0, 20_000.0))
    }
}

fn pairs(v: &Value) -> Vec<(f64, f64)> {
    v.as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?))).collect()
}

impl Scene {
    fn time(&self, i: usize) -> f64 { self.start + i as f64 * self.step }
    fn near(&self, t: f64) -> usize { (((t - self.start) / self.step).round().max(0.0) as usize).min(self.values.len() - 1) }
    /// The points of a stretch and one beyond on each side.
    fn part(&self, a: f64, b: f64) -> (usize, usize) {
        ((((a - self.start) / self.step).floor().max(0.0) as usize).min(self.values.len() - 1), (((b - self.start) / self.step).ceil().max(0.0) as usize).min(self.values.len() - 1))
    }
    fn level(&self, t: f64) -> f64 { self.values[self.near(t)] }

    /// The trace as the panel can show it. Every pixel keeps its lowest and highest point, so that no
    /// spike vanishes.
    fn trace(&self, p: &Panel, a: f64, b: f64) -> Vec<(f64, f64)> {
        let (i0, i1) = self.part(a, b);
        let per = (((i1 - i0) as f64 / (p.w * 1.5)) as usize).max(1);
        let mut out = vec![];
        for i in (i0..=i1).step_by(per) {
            let few = (i..(i + per).min(i1 + 1)).filter(|j| self.values[*j].is_finite());
            let (lo, hi) = (few.clone().min_by(|a, b| self.values[*a].total_cmp(&self.values[*b])), few.max_by(|a, b| self.values[*a].total_cmp(&self.values[*b])));
            if let (Some(lo), Some(hi)) = (lo, hi) {
                out.push(p.at((self.time(lo.min(hi)), self.values[lo.min(hi)])));
                if lo != hi { out.push(p.at((self.time(lo.max(hi)), self.values[lo.max(hi)]))) }
            }
        }
        out
    }

    fn panel(&self, pen: &mut Pen, p: &Panel, clip: &str, bottom: bool, numbers: bool, label: &dyn Fn(&Peak) -> bool) {
        // Marks and lines behind everything.
        let across = ticks(p.v.0, p.v.1, p.h / 44.0);
        for (v, t) in across.iter().zip(labels(&across)) {
            let y = p.at((0.0, *v)).1.round() + 0.5;
            pen.line((p.x, y), (p.x + p.w, y), GRID, 1.0);
            pen.text(&t, p.x - 9.0, y + 3.8, 11.0, false, Side::Right, SOFT, false);
        }
        let _ = write!(pen.out, "<clipPath id=\"{clip}\"><rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\"/></clipPath><g clip-path=\"url(#{clip})\">", p.x, p.y, p.w, p.h);
        let mut notes = vec![];
        for (a, b, why) in [(self.start.min(p.t.0), self.searched.0, "Not integrated"), (self.searched.1, p.t.1, "Not integrated")].into_iter().chain(self.gaps.iter().map(|g| (g.0, g.1, "No points here"))) {
            let (a, b) = (a.max(p.t.0), b.min(p.t.1));
            if b > a {
                let (x0, x1) = (p.at((a, 0.0)).0, p.at((b, 0.0)).0);
                pen.rect(x0, p.y, x1 - x0, p.h, WASH);
                if x1 - x0 > wide(why, 11.0, false) + 16.0 { notes.push((why, x0 + 8.0)) }
            }
        }
        let seen: Vec<&Peak> = self.peaks.iter().filter(|q| q.span.1 >= p.t.0 && q.span.0 <= p.t.1).collect();
        let shape = |l: &[(f64, f64)]| -> Vec<(f64, f64)> { l.iter().map(|q| p.at(*q)).collect() };
        for q in &seen {
            // Fitted peaks share the trace, so each is drawn as its own curve.
            let mut area = if q.outline.is_empty() { self.trace(p, q.span.0, q.span.1) } else { shape(&q.outline) };
            if q.outline.is_empty() { area.extend(shape(&q.under).into_iter().rev()) }
            pen.path(&area, &format!("fill=\"{}\" fill-opacity=\"{}\"", q.colour, if q.name.is_some() { 0.3 } else { 0.2 }));
            if !q.outline.is_empty() { pen.path(&shape(&q.outline), &format!("fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"", q.colour)) }
        }
        let trace = self.trace(p, p.t.0, p.t.1);
        pen.path(&trace, &format!("fill=\"none\" stroke=\"{INK}\" stroke-width=\"1.35\" stroke-linejoin=\"round\""));
        let (i0, i1) = self.part(p.t.0, p.t.1);
        if ((i1 - i0) as f64) < p.w / 9.0 {
            // Few enough points to see each one that was measured.
            for q in &trace { let _ = write!(pen.out, "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"1.9\" fill=\"{INK}\"/>", q.0, q.1); }
        }
        for q in &seen {
            let (colour, thick) = if q.hand { (HAND, 2.4) } else { (LINE, 1.6) };
            let under = shape(&q.under);
            pen.path(&under, &format!("fill=\"none\" stroke=\"{colour}\" stroke-width=\"{thick}\""));
            if !q.outline.is_empty() { continue }
            for (cut, t, foot) in [(q.cut.0, q.span.0, under.first()), (q.cut.1, q.span.1, under.last())] {
                if let (true, Some(foot)) = (cut, foot) { pen.line(*foot, p.at((t, self.level(t))), colour, 1.2) }
            }
            // Where a baseline starts and ends.
            for foot in [under.first(), under.last()].into_iter().flatten() {
                pen.line((foot.0, foot.1 - 4.0), (foot.0, foot.1 + 4.0), colour, thick);
            }
        }
        pen.out.push_str("</g>");
        for (why, x) in notes { pen.text(why, x, p.y + 16.0, 11.0, false, Side::Left, SOFT, false) }
        // The time axis.
        let base = p.y + p.h + 0.5;
        pen.line((p.x, base), (p.x + p.w, base), AXIS, 1.0);
        let along = ticks(p.t.0, p.t.1, p.w / 84.0);
        for (v, t) in along.iter().zip(labels(&along)) {
            let x = p.at((*v, 0.0)).0.round() + 0.5;
            pen.line((x, base), (x, base + 4.0), AXIS, 1.0);
            if numbers { pen.text(&t, x, base + 17.0, 11.0, false, Side::Middle, SOFT, false) }
        }
        if numbers { pen.text(&self.axis, p.x + p.w, base + 32.0, 11.0, false, Side::Right, SOFT, false) }
        self.names(pen, p, bottom, &seen, label);
    }

    /// Numbers and names above the peaks. Named ones, then the tallest, choose their place first.
    fn names(&self, pen: &mut Pen, p: &Panel, bottom: bool, seen: &[&Peak], label: &dyn Fn(&Peak) -> bool) {
        let mut order: Vec<&&Peak> = seen.iter().filter(|q| label(q) && q.top.0 >= p.t.0 && q.top.0 <= p.t.1).collect();
        order.sort_by(|a, b| (b.name.is_some(), b.top.1).partial_cmp(&(a.name.is_some(), a.top.1)).unwrap_or(std::cmp::Ordering::Equal));
        let mut taken: Vec<(f64, f64, f64)> = vec![];
        for q in order {
            let mut text = q.n.to_string();
            if let Some(name) = &q.name { text = format!("{text} {}", cut(&pen.name(name), 11.0, true, 180.0)) }
            if q.hand { text += ", by hand" }
            let bold = q.name.is_some();
            let half = wide(&text, 11.0, bold) / 2.0 + 4.0;
            let (x, top) = p.at(q.top);
            let ceiling = if bottom { p.y + 11.0 } else { p.y - 2.0 };
            let top = (top - 7.0).clamp(ceiling, p.y + p.h - 6.0);
            let mut best: Option<(f64, f64, f64)> = None;
            for up in [0.0, 13.0, 26.0, 39.0] {
                for side in [0.0, 1.0, -1.0] {
                    let mid = (x + side * (half - 6.0)).clamp(p.x + half, (p.x + p.w - half).max(p.x + half));
                    let y = top - up;
                    if y < ceiling || taken.iter().any(|t| (t.0 - mid).abs() < t.2 + half && (t.1 - y).abs() < 13.0) { continue }
                    // How much of the text would lie on a taller neighbour.
                    let on = (-4..=4).filter(|k| { let t = p.t.0 + (mid + *k as f64 / 4.0 * (half - 4.0) - p.x) / p.w * (p.t.1 - p.t.0); p.at((t, self.level(t))).1 < y + 2.0 }).count() as f64;
                    let cost = on * 1.1 + up / 13.0 + if side == 0.0 { 0.0 } else { 0.6 };
                    if best.is_none_or(|b| cost < b.0) { best = Some((cost, mid, y)) }
                }
            }
            let Some((_, mid, y)) = best else { continue };
            taken.push((mid, y, half));
            pen.text(&text, mid, y, 11.0, bold, Side::Middle, if q.hand { HAND } else if bold { INK } else { SOFT }, true);
        }
    }

    /// Lowest and highest value in view.
    fn reach(&self) -> (f64, f64) {
        let (a, b) = self.part(self.view.0, self.view.1);
        self.values[a..=b].iter().filter(|v| v.is_finite()).fold((f64::MAX, f64::MIN), |r, v| (r.0.min(*v), r.1.max(*v)))
    }

    /// The range of the lower panel. It starts from the baselines, so that a trace that floats or
    /// drifts is still seen from its foot.
    fn foot(&self, lo: f64, range: f64) -> (f64, f64) {
        // Lines drawn by hand do not count: one that climbs a peak would lift the panel off its foot.
        let ends = self.peaks.iter().filter(|q| !q.hand).flat_map(|q| &q.under).filter(|q| q.0 >= self.view.0 && q.0 <= self.view.1).map(|q| q.1);
        let (a, b) = ends.fold((f64::MAX, f64::MIN), |r, v| (r.0.min(v), r.1.max(v)));
        let (a, b) = if a > b { (lo, lo) } else { (a, b) };
        // A trace that sinks a little below its baselines is shown whole. A deep dip is cut off.
        (a.min(if lo > a - BOTTOM * range { lo } else { a }) - 0.012 * range, b + BOTTOM * range)
    }

    /// The whole picture as SVG.
    fn draw(&self, w: f64, h: f64, panels: &str, outlines: bool) -> (String, Value) {
        let mut pen = Pen { out: String::new(), outlines };
        let (left, right) = (72.0, 18.0);
        let (lo, hi) = self.reach();
        let range = if hi > lo { hi - lo } else { 1.0 };
        let full = (lo - 0.03 * range, hi + 0.1 * range);
        let foot = self.foot(lo, range);
        let part = 100.0 * (foot.1 - foot.0) / range;
        pen.text(&cut(&pen.name(&self.title), 15.0, true, w - 40.0), 20.0, 27.0, 15.0, true, Side::Left, INK, false);
        // The key to the two kinds of baseline, where both or the rarer one can be seen.
        let hand = self.peaks.iter().any(|q| q.hand && q.span.1 >= self.view.0 && q.span.0 <= self.view.1);
        let mut key = w - right;
        for (word, colour, thick) in [("drawn by hand", HAND, 2.4), ("baseline", LINE, 1.6)].into_iter().filter(|k| hand || k.1 != HAND) {
            pen.text(word, key, 46.0, 11.0, false, Side::Right, SOFT, false);
            let x = key - wide(word, 11.0, false) - 7.0;
            pen.line((x - 18.0, 42.0), (x, 42.0), colour, thick);
            key = x - 34.0;
        }
        pen.text(&cut(&pen.name(&self.about), 12.0, false, key - 24.0), 20.0, 46.0, 12.0, false, Side::Left, SOFT, false);
        let (top, end) = (84.0, h - 42.0);
        let (inner, gap) = (w - left - right, 44.0);
        let both = panels == "both";
        let tall = if both { (end - top - gap) * 0.54 } else { end - top };
        let units = pen.name(&self.units);
        let foot_said = format!("The bottom {}%, in {units}", sig(&json!((part * 10.0).round() / 10.0)));
        if panels != "baseline" {
            let p = Panel { x: left, y: top, w: inner, h: tall, t: self.view, v: full };
            pen.text(&format!("Whole height, in {units}"), 20.0, top - 14.0, 11.0, true, Side::Left, SOFT, false);
            // With a lower panel, small peaks get their names there.
            self.panel(&mut pen, &p, "whole", false, !both, &|q| !both || q.top.1 > foot.1 || q.top.1 <= foot.0);
        }
        if panels != "full" {
            let y = if both { top + tall + gap } else { top };
            let p = Panel { x: left, y, w: inner, h: end - y, t: self.view, v: foot };
            pen.text(&foot_said, 20.0, y - 14.0, 11.0, true, Side::Left, SOFT, false);
            self.panel(&mut pen, &p, "bottom", true, true, &|q| !both || (q.top.1 <= foot.1 && q.top.1 > foot.0));
        }
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" font-family=\"Inter, Helvetica, Arial, sans-serif\"><title>{}</title><rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>{}</svg>", escaped(&self.title), pen.out);
        (svg, json!({ "whole": [sig(&json!(full.0)), sig(&json!(full.1))], "bottom": [sig(&json!(foot.0)), sig(&json!(foot.1))] }))
    }
}

fn png(svg: &str, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let sorry = |e: String| format!("the picture could not be drawn: {e}");
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default(), &resvg::usvg::Resolvers::default()).map_err(|e| sorry(e.to_string()))?;
    let mut map = resvg::tiny_skia::Pixmap::new(w, h).ok_or("the picture has no size")?;
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut map.as_mut());
    map.encode_png().map_err(|e| sorry(e.to_string()))
}

/// Choose the run and the stretch, keeping the original peak indices for drawing.
fn scene(s: &Session, p: &Value, v: &Value, ids: &[u32], n: usize, a: &Value) -> Result<(Scene, Option<String>), String> {
    let (r, item) = (&v["runs"][n - 1], &p["runs"][n - 1]);
    let i = s.engine.which(ids[n - 1], &item["signal"])?;
    let sig_ = &s.signals[&ids[n - 1]][i];
    let values: Vec<f64> = sig_["values"].as_array().into_iter().flatten().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect();
    let (start, step) = (sig_["start_min"].as_f64().unwrap_or(0.0), sig_["step_min"].as_f64().unwrap_or(0.0));
    if values.len() < 2 || !step.is_finite() || step <= 0.0 {
        return Err("this signal holds too few points to draw".into());
    }
    let unit = sig_["axis"].as_str().unwrap_or("min");
    let end = start + step * (values.len() - 1) as f64;
    let compounds: Vec<&Value> = p["method"]["compounds"].as_array().into_iter().flatten().collect();
    let amounts: Vec<&Value> = r["amounts"].as_array().into_iter().flatten().collect();
    let named = |k: usize| amounts.iter().find(|x| x["peak"].as_u64() == Some(k as u64)).copied();
    let t = |q: &Value, k: &str| q[k].as_f64().unwrap_or(0.0);
    let peaks: Vec<Peak> = r["peaks"].as_array().into_iter().flatten().enumerate().map(|(k, q)| {
        let name = named(k).and_then(|x| x["compound"].as_str()).map(String::from);
        let place = name.as_ref().and_then(|n| compounds.iter().position(|c| c["name"] == **n));
        let mut under = pairs(&q["baseline_curve"]);
        if under.is_empty() { under = vec![(t(q, "start_min"), q["baseline"][0].as_f64().unwrap_or(0.0)), (t(q, "end_min"), q["baseline"][1].as_f64().unwrap_or(0.0))] }
        let kind = q["kind"].as_str().unwrap_or("").as_bytes();
        let at = ((t(q, "retention_min") - start) / step).round().clamp(0.0, (values.len() - 1) as f64) as usize;
        Peak { n: k + 1, name, colour: place.map_or(PLAIN, |c| COLOURS[c % 8]), top: (t(q, "retention_min"), values[at]), span: (t(q, "start_min"), t(q, "end_min")), under, outline: pairs(&q["outline"]), cut: (kind.first() == Some(&b'V'), kind.get(1) == Some(&b'V')), hand: q["manual"] == true }
    }).collect();

    // The stretch to show, and why.
    let mut missing = None;
    let around = |q: &Peak, half: f64| (q.span.0 - 3.0 * half, q.span.1 + 3.0 * half);
    let half = |k: usize| r["peaks"][k]["width_half_min"].as_f64().filter(|w| *w > 0.0).unwrap_or(10.0 * step);
    let view = if let Some(name) = a["compound"].as_str() {
        let names = || compounds.iter().filter_map(|c| c["name"].as_str());
        let c = compounds.iter().find(|c| c["name"] == name).ok_or_else(|| format!("compound \"{}\" is not in the method.{} It has: {}", tidy(name), meant(name, names()), if compounds.is_empty() { "nothing".into() } else { names().collect::<Vec<_>>().join(", ") }))?;
        match amounts.iter().find(|x| x["compound"] == name).and_then(|x| x["peak"].as_u64()) {
            Some(k) => around(&peaks[k as usize], half(k as usize)),
            None => {
                let (mid, w) = (t(c, "retention_min"), c["window_min"].as_f64().unwrap_or(0.15));
                missing = Some(format!("{name} was not found in this run. This is where it was looked for: {} {}, give or take {}", sig(&json!(mid)), unit, sig(&json!(w))));
                (mid - 4.0 * w, mid + 4.0 * w)
            }
        }
    } else if let Some(k) = a["peak"].as_f64().map(|k| k as usize) {
        let q = peaks.get(k - 1).ok_or_else(|| format!("there is no peak {k}. This run has {}", peaks.len()))?;
        around(q, half(k - 1))
    } else {
        (a["from"].as_f64().unwrap_or(start), a["to"].as_f64().unwrap_or(end))
    };
    let view = (view.0.max(start), view.1.min(end));
    if view.1 - view.0 < step {
        return Err(format!("that stretch holds no points. The run goes from {} to {} {unit}", sig(&json!(start)), sig(&json!(end))));
    }
    let set = &p["method"]["integration"];
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let sample = r["sample"].as_str().filter(|x| !x.is_empty()).or(r["file"].as_str()).unwrap_or("Run").to_string();
    let title = match (a["compound"].as_str(), a["peak"].as_u64()) { (Some(c), _) => format!("{sample}: {c}"), (_, Some(k)) => format!("{sample}: peak {k}"), _ => sample };
    let mut about = vec![if ids.len() > 1 { format!("Run {n}") } else { String::new() }, text(&r["file"]), text(&sig_["name"])];
    about.push(format!("{} to {} {unit}", sig(&json!((view.0 * 1000.0).round() / 1000.0)), sig(&json!((view.1 * 1000.0).round() / 1000.0))));
    about.retain(|x| !x.is_empty());
    about.dedup();
    let scene = Scene {
        title, about: about.join("  ·  "), units: text(&sig_["units"]), axis: sig_["axis"].as_str().unwrap_or("minutes").into(), start, step, values, gaps: pairs(&sig_["gaps"]),
        searched: (set["from_min"].as_f64().unwrap_or(f64::MIN), set["to_min"].as_f64().unwrap_or(f64::MAX)), peaks, view,
    };
    let (lo, hi) = scene.reach();
    if lo > hi || !(hi - lo).is_finite() || (hi - lo) > 1e300 {
        return Err("the values in this stretch cannot be drawn".into());
    }
    Ok((scene, missing))
}

/// Each chart is its own SVG so its clip paths belong to that chart alone.
pub fn chart(s: &Session, p: &Value, v: &Value, ids: &[u32], n: usize) -> Result<String, String> {
    let (scene, _) = scene(s, p, v, ids, n, &Value::Null)?;
    Ok(to_base64(scene.draw(980.0, 460.0, "both", false).0.as_bytes()))
}

pub fn tool(s: &mut Session, a: &Value) -> Result<Value, String> {
    let to = a["save_as"].as_str();
    if let Some(to) = to { may_write(to, &["svg", "png"])? }
    let given = |k: &str| !a[k].is_null();
    let stretch = given("from") || given("to");
    if [given("compound"), given("peak"), stretch].iter().filter(|x| **x).count() > 1 {
        return Err("choose one: compound, peak, or a stretch with from and to".into());
    }
    let ((p, v), ids) = tools::changed(s, a)?;
    let n = match a["run"].as_f64() {
        Some(n) if n as usize > ids.len() => return Err(format!("there is no run {n}. The sequence has {}", ids.len())),
        Some(n) => n as usize,
        None if ids.len() == 1 => 1,
        None => return Err(format!("say which run, from 1 to {}", ids.len())),
    };
    let (scene, missing) = scene(s, &p, &v, &ids, n, a)?;
    let r = &v["runs"][n - 1];
    let sig_ = &s.signals[&ids[n - 1]][s.engine.which(ids[n - 1], &p["runs"][n - 1]["signal"])?];
    let view = scene.view;
    let named = |k: usize| r["amounts"].as_array().into_iter().flatten().find(|x| x["peak"].as_u64() == Some(k as u64));
    let size = |k: &str, other: f64| a[k].as_f64().unwrap_or(other);
    let (w, h) = (size("width", 1200.0), size("height", 640.0));
    let panels = a["panels"].as_str().unwrap_or("both");
    let (outlined, heights) = scene.draw(w, h, panels, true);
    let picture = png(&outlined, w as u32, h as u32)?;
    let svg = to.is_some_and(|t| t.to_lowercase().ends_with(".svg"));
    if let Some(to) = to {
        let body = if svg { scene.draw(w, h, panels, false).0.into_bytes() } else { picture.clone() };
        write_new(to, &["svg", "png"], &body)?;
    }

    // The numbers that belong to the picture.
    let seen: Vec<&Peak> = scene.peaks.iter().filter(|q| q.top.0 >= view.0 && q.top.0 <= view.1).collect();
    let mut remarks: Vec<(String, Vec<String>)> = vec![];
    let rows: Vec<Value> = seen.iter().take(LISTED).map(|q| {
        let (full, x) = (&r["peaks"][q.n - 1], named(q.n - 1));
        let said = x.map_or(&full["warnings"], |x| &x["flags"]).as_array().into_iter().flatten().chain(x.map(|x| &x["note"])).filter_map(Value::as_str);
        for t in said.chain(q.hand.then_some("baseline drawn by hand")) {
            match remarks.iter_mut().find(|m| m.0 == t) { Some(m) => m.1.push(q.n.to_string()), None => remarks.push((t.into(), vec![q.n.to_string()])) }
        }
        json!([q.n, q.name, sig(&full["retention_min"]), sig(&full["area"]), sig(&full["height"]), x.map(amount_of)])
    }).collect();
    let mut o = json!({
        "amount_unit": v["amount_unit"], "run": n, "sample": r["sample"], "file": r["file"], "signal": sig_["name"], "units": sig_["units"], "measured_in": crate::brief::along(r), "area_unit": r["area_unit"], "from": sig(&json!(view.0)), "to": sig(&json!(view.1)), "heights": heights, "not_found": missing,
        "columns": ["peak", "compound", "retention_min", "area", "height", "amount"], "rows": rows,
        "peaks_not_listed": (seen.len() > LISTED).then(|| format!("{} more in this stretch. Look at a shorter one", seen.len() - LISTED)),
        "remarks": remarks.into_iter().map(|(t, at)| json!({ "text": t, "peaks": at.join(", ") })).collect::<Vec<_>>(),
        "edits": v["edits"].as_array().map(|l| l.iter().filter(|e| e["run"] == n).cloned().collect::<Vec<_>>()), "saved": to,
    });
    crate::brief::round_edits(&mut o);
    let names = [&scene.title, &scene.about, &scene.units].into_iter().chain(seen.iter().filter_map(|q| q.name.as_ref()));
    if !svg && names.into_iter().any(|t| drawable(t).1) {
        o["not_drawn"] = json!("Some names hold characters this picture has no shapes for, and it says so in their place. Saved as .svg it shows them");
    }
    crate::brief::lean(&mut o);
    if seen.is_empty() { o["note"] = json!("no peak in this stretch") }
    o["picture"] = json!(to_base64(&picture));
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_read_well() {
        assert_eq!(labels(&ticks(0.0, 10.0, 5.0)), ["0", "2", "4", "6", "8", "10"]);
        assert_eq!(labels(&ticks(-0.1, 0.3, 4.0)), ["-0.1", "0.0", "0.1", "0.2", "0.3"]);
        assert_eq!(labels(&ticks(0.0, 2_000_000.0, 2.0)), ["0", "1,000,000", "2,000,000"]);
        assert!(ticks(1e15, 1e15 + 1.0, 5.0).len() <= 60);
    }

    #[test]
    fn every_line_of_the_letter_table_is_read() {
        assert_eq!(letters().len(), include_str!("../font/inter.txt").lines().count());
        assert_eq!(joined().len(), include_str!("../font/marks.txt").lines().count());
        for c in ('!'..='~').chain("µ°·…−²³éüßñŁőşțΩЖя₂".chars()) {
            assert!(letters().contains_key(&(400, c)) && letters().contains_key(&(600, c)), "{c}");
        }
    }

    #[test]
    fn a_name_is_drawn_or_the_picture_says_what_it_is() {
        let said = |t: &str| drawable(t);
        for t in ["Café 5 µg/mL", "Łódź próbka 3", "Şeker çözeltisi", "Кофе проба 2", "Καφεΐνη", "Cà phê sữa đá", "a  b "] {
            assert_eq!(said(t), (t.to_string(), false));
        }
        // The same letters as a Mac stores them in the name of a file: letter and mark apart.
        assert_eq!(said("Cafe\u{301} Cu\u{308}vette sữa".replace('ữ', "u\u{31b}\u{303}").as_str()), ("Café Cüvette sữa".into(), false));
        for (name, picture) in [
            ("咖啡样品 3", "[4 Chinese characters] 3"), ("标准 品 5 mg", "[3 Chinese characters] 5 mg"), ("コーヒー豆.cdf", "[5 Japanese characters].cdf"),
            ("커피 1", "[2 Korean characters] 1"), ("قهوة", "[4 Arabic characters]"), ("Blank ☕", "Blank [1 other character]"), ("ＡＢ１２（空白）", "AB12([2 Chinese characters])"),
        ] {
            assert_eq!(said(name), (picture.to_string(), true), "{name}");
        }
        assert!(wide("咖啡", 10.0, false) == 20.0);
    }

    #[test]
    fn names_cannot_become_markup() {
        assert_eq!(escaped("<script>&\"\u{1b}[2J"), "&lt;script&gt;&amp;&quot;\u{FFFD}[2J");
    }
}
