//! Excel workbooks (.xlsx, .xlsm) that hold traces. Every sheet is written out as text, one line for
//! each row, and read like any other table, so a workbook and the CSV saved from it give the same
//! run. Several sheets with a trace are several runs.
use super::{listed, table::read_table, xml, zip::Zip, Read, ReadError};
use std::{borrow::Cow, collections::{HashMap, HashSet}, fmt::Write};

/// The most that all parts of one workbook which stay in memory together may unpack to.
const ROOM: usize = 512 << 20;
/// The most that all its sheets may unpack to while we look for the ones with a trace.
const ALL: usize = 1 << 30;
/// Sheets of cells pack to a tenth or a thirtieth. What grows more than 200 times was made to fill the
/// memory. Small files may, up to this size.
const SMALL: usize = 64 << 20;
/// The most sheets a workbook may have. All of them are looked at.
const SHEETS: usize = 1_000;
/// Cells, empty ones before a full one included, that a whole workbook may have beyond what its size
/// explains. A column far to the right costs its rows as many as there are columns before it.
const CELLS: usize = 16_000_000;
/// How many rows tell whether a sheet holds a trace.
const GLANCE: usize = 300;
/// The last column Excel has.
const COLUMNS: usize = 16_384;

pub fn is(z: &Zip) -> bool {
    z.parts.iter().any(|p| ["xl/workbook.xml", "xl/workbook.bin"].iter().any(|n| p.name.eq_ignore_ascii_case(n))) || z.parts.iter().any(|p| p.name == "content.xml") && z.parts.iter().any(|p| p.name == "mimetype")
}

struct Sheet {
    name: String,
    /// Where it lies in the archive.
    part: usize,
}

/// The parts of a workbook that all sheets share.
struct Book {
    sheets: Vec<Sheet>,
    strings: Vec<String>,
    /// For every style of cell, whether it shows its number as a time or a date.
    looks: Vec<Look>,
    /// The sheets its author hid.
    hidden: Vec<String>,
    room: usize,
    /// What all sheets together may still unpack to, and make in cells and in letters. A text or a
    /// sheet that is used many times takes hardly any space in the file, but its full size here.
    all: usize,
    cells: usize,
    letters: usize,
    /// The first cell of the sheet written out last that holds a formula and not what comes out of it.
    blank: Option<String>,
}

fn too_much() -> ReadError {
    ReadError::NotThisFormat("this workbook unfolds to far more cells and text than a trace needs. Save the sheet with the trace as CSV and open that".into())
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Number,
    Time,
    Date,
}

/// Every opening mark in some XML: its name without a prefix, the mark itself, and where the text
/// after it starts.
struct Marks<'a> {
    x: &'a str,
    at: usize,
}

impl<'a> Iterator for Marks<'a> {
    type Item = (&'a str, &'a str, usize);
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let from = self.at + self.x.get(self.at..)?.find('<')?;
            let to = from + xml::end(&self.x[from..])? + 1;
            self.at = to;
            let mark = &self.x[from..to];
            let name = mark[1..mark.len() - 1].split(|c: char| c.is_ascii_whitespace() || c == '/').next().unwrap_or("");
            if !mark.starts_with("</") && !name.starts_with(['?', '!']) {
                return Some((name.rsplit(':').next().unwrap_or(name), mark, to));
            }
        }
    }
}

fn marks(x: &str) -> Marks<'_> {
    Marks { x, at: 0 }
}

/// The text from here to the next mark, with what stands for special letters put back.
fn text_at(x: &str, at: usize) -> Cow<'_, str> {
    let raw = &x[at..at + x[at..].find('<').unwrap_or(0)];
    if raw.contains('&') { Cow::Owned(xml::plain(raw)) } else { Cow::Borrowed(raw) }
}

fn decode(b: Vec<u8>) -> String {
    match String::from_utf8(b) {
        Ok(s) => xml::told(s),
        Err(e) => xml::decode(e.as_bytes()),
    }
}

impl Book {
    fn open(z: &Zip) -> Result<Self, ReadError> {
        let packed: usize = z.parts.iter().map(|p| p.packed()).sum();
        let mut room = packed.saturating_mul(200).saturating_add(SMALL).min(ROOM);
        let find = |name: &str| z.parts.iter().position(|p| p.name.trim_start_matches('/').eq_ignore_ascii_case(name));
        if z.parts.iter().any(|p| p.name == "content.xml") {
            return Err(ReadError::NotThisFormat("this is an OpenDocument spreadsheet. Save it as .xlsx or CSV and open that".into()));
        }
        let mut names = HashSet::new();
        if let Some(p) = z.parts.iter().find(|p| !names.insert(p.name.trim_start_matches('/').to_ascii_lowercase())) {
            return Err(ReadError::Damaged(format!("this workbook holds {} twice, and the two may differ. Open it in Excel, save it again and open that", p.name)));
        }
        let mut part = |name: &str| find(name).map(|i| z.parts[i].unpack(&mut room)).transpose().map(|b| b.map(decode));
        let Some(book) = part("xl/workbook.xml")? else { return Err(ReadError::NotThisFormat("this is a binary Excel workbook (.xlsb). Save it as .xlsx or CSV and open that".into())) };
        if marks(&book).filter(|m| m.0 == "sheet").count() > SHEETS {
            return Err(ReadError::NotThisFormat(format!("this workbook has more than {SHEETS} sheets. Save the one with the trace as CSV and open that")));
        }
        let links = part("xl/_rels/workbook.xml.rels")?.unwrap_or_default();
        let targets: HashMap<String, String> = marks(&links).filter(|m| m.0 == "Relationship").filter_map(|m| Some((xml::attribute(m.1, "Id")?, xml::attribute(m.1, "Target")?))).collect();
        let mut sheets: Vec<(Sheet, bool)> = marks(&book).filter(|m| m.0 == "sheet").filter_map(|(_, mark, _)| {
            let id = xml::attribute(mark, "r:id").or_else(|| mark.split_once(":id=\"").and_then(|r| r.1.split('"').next()).map(String::from))?;
            let target = targets.get(&id)?;
            let path = if let Some(whole) = target.strip_prefix('/') { whole.to_string() } else { format!("xl/{target}") };
            let hidden = xml::attribute(mark, "state").is_some_and(|s| s != "visible");
            // Charts have a sheet of their own, without cells.
            Some((Sheet { name: xml::attribute(mark, "name").unwrap_or_default(), part: find(&path).filter(|_| !path.contains("chartsheets"))? }, hidden))
        }).collect();
        let mut parts = HashSet::new();
        if !sheets.iter().all(|s| parts.insert(s.0.part)) {
            return Err(ReadError::Damaged("two sheets of this workbook are one and the same".into()));
        }
        // What its author hid is not meant to be seen, unless there is nothing else.
        let mut hidden = vec![];
        if sheets.iter().any(|s| !s.1) {
            hidden = sheets.iter().filter(|s| s.1).map(|s| s.0.name.clone()).collect();
            sheets.retain(|s| !s.1);
        }
        let strings = part("xl/sharedStrings.xml")?.map(|x| strings(&x)).unwrap_or_default();
        let looks = part("xl/styles.xml")?.map(|x| looks(&x)).unwrap_or_default();
        if sheets.is_empty() {
            return Err(ReadError::NotThisFormat("this workbook names no sheet with cells".into()));
        }
        Ok(Book { sheets: sheets.into_iter().map(|s| s.0).collect(), strings, looks, hidden, room, all: ALL, cells: CELLS, letters: SMALL, blank: None })
    }

    /// The first rows of a sheet as text, or all of them.
    fn text(&mut self, z: &Zip, k: usize, rows: usize) -> Result<String, ReadError> {
        // Of the room only what stays in memory together counts, and that is one sheet at a time.
        let mut room = self.room.min(self.all);
        let x = decode(z.parts[self.sheets[k].part].unpack(&mut room)?);
        self.all = self.all.saturating_sub(x.len());
        // A full cell takes at least sixteen letters of XML, and its text is rarely longer than that.
        let mut cells = self.cells.saturating_add(x.len() / 16);
        let mut letters = self.letters.saturating_add(x.len().saturating_mul(4));
        let (mut out, mut wide, mut next, mut seen, mut cell) = (String::new(), 0, 0, 0, None);
        // A cell with a formula, until its result turns up.
        let (mut formula, mut stands): (Option<String>, &str) = (None, "");
        self.blank = None;
        for (name, mark, at) in marks(&x) {
            if matches!(name, "row" | "c") {
                self.blank = self.blank.take().or(formula.take());
            }
            match name {
                "row" => {
                    if seen == rows {
                        break;
                    }
                    out.push('\n');
                    (seen, wide, next, cell) = (seen + 1, 0, 0, None);
                }
                "c" => {
                    // A cell need not say where it stands. Then it follows the one before, empty or not.
                    let here = xml::attribute(mark, "r").and_then(|r| column(&r)).unwrap_or(next).max(next);
                    next = here + 1;
                    if here >= COLUMNS {
                        return Err(ReadError::Damaged("a cell of this workbook lies outside its sheet".into()));
                    }
                    let look = xml::attribute(mark, "s").and_then(|s| self.looks.get(s.parse::<usize>().ok()?).copied()).unwrap_or(Look::Number);
                    stands = mark;
                    cell = Some((here, xml::attribute(mark, "t").unwrap_or_default(), look));
                }
                "f" => formula = Some(xml::attribute(stands, "r").unwrap_or_else(|| "?".into())),
                // The value of a cell, or a piece of text written straight into it.
                "v" | "t" => {
                    let Some((here, kind, look)) = &cell else { continue };
                    let raw = text_at(&x, at);
                    if kind == "str" || !raw.trim().is_empty() {
                        formula = None;
                    }
                    let shown = match kind.as_str() {
                        "s" => raw.trim().parse::<usize>().ok().and_then(|i| self.strings.get(i)).map_or("", String::as_str).into(),
                        "" | "n" => match (look, raw.trim().parse::<f64>()) {
                            (Look::Time, Ok(v)) if (0.0..1000.0).contains(&v) => Cow::Owned(clock(v)),
                            (Look::Date | Look::Time, Ok(_)) => "date".into(),
                            _ => raw,
                        },
                        _ => raw,
                    };
                    cells = cells.checked_sub(here.saturating_sub(wide)).ok_or_else(too_much)?;
                    letters = letters.checked_sub(shown.len()).ok_or_else(too_much)?;
                    // A cell of several pieces of text goes on where it was.
                    (wide..*here).for_each(|_| out.push('\t'));
                    wide = wide.max(*here);
                    out.extend(shown.chars().map(|c| match c {
                        '\t' | '\n' | '\r' => ' ',
                        '"' => '\'',
                        c => c,
                    }));
                }
                _ => {}
            }
        }
        self.blank = self.blank.take().or(formula);
        // What a sheet did not need of its own share does not help the next one.
        (self.cells, self.letters) = (self.cells.min(cells), self.letters.min(letters));
        Ok(out)
    }

    /// The first rows of a sheet as a run, or all of them.
    fn run(&mut self, z: &Zip, k: usize, rows: usize, unit: Option<&str>) -> Result<Read, ReadError> {
        let text = self.text(z, k, rows)?;
        let run = read_table(text.as_bytes(), unit);
        match &self.blank {
            // Programs other than Excel leave the results of formulas out. A trace must not go on without them.
            Some(cell) if run.as_ref().map_or(true, |r| r.signals.iter().any(|s| !s.gaps.is_empty())) => Err(ReadError::NotThisFormat(format!("the result of the formula in cell {cell} was never saved in this workbook. Open it in Excel or LibreOffice, save it, and open it here again"))),
            _ => run,
        }
    }
}

/// Which column "BC12" stands in, from 0.
fn column(cell: &str) -> Option<usize> {
    let letters = cell.bytes().take_while(u8::is_ascii_alphabetic);
    letters.take(4).fold(None, |n, c| Some(n.map_or(0, |n: usize| n + 1) * 26 + (c.to_ascii_uppercase() - b'A') as usize))
}

/// A share of a day as hours, minutes and seconds.
fn clock(days: f64) -> String {
    let ms = (days * 86_400_000.0).round() as u64;
    format!("{}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

fn strings(x: &str) -> Vec<String> {
    let (mut out, mut sound): (Vec<String>, bool) = (vec![], false);
    for (name, _, at) in marks(x) {
        match name {
            "si" => (_, sound) = (out.push(String::new()), false),
            "r" => sound = false,
            // How to pronounce it, which is not part of the text.
            "rPh" => sound = true,
            "t" if !sound => if let Some(s) = out.last_mut() {
                let _ = write!(s, "{}", text_at(x, at));
            },
            _ => {}
        }
    }
    out
}

fn looks(x: &str) -> Vec<Look> {
    let number = |mark: &str, name: &str| xml::attribute(mark, name).and_then(|v| v.parse::<u32>().ok());
    let mut own: HashMap<u32, Look> = HashMap::new();
    for m in marks(x).filter(|m| m.0 == "numFmt") {
        if let (Some(id), Some(code)) = (number(m.1, "numFmtId"), xml::attribute(m.1, "formatCode")) {
            own.entry(id).or_insert_with(|| look(&code));
        }
    }
    let mut inside = false;
    marks(x).filter_map(|(name, mark, _)| {
        match name {
            "cellXfs" => inside = true,
            "cellStyles" | "dxfs" | "cellStyleXfs" => inside = false,
            "xf" if inside => {
                let id = number(mark, "numFmtId").unwrap_or(0);
                return Some(match id {
                    14..=17 | 22 | 27..=31 | 36 | 50..=58 => Look::Date,
                    18..=21 | 32..=35 | 45..=47 => Look::Time,
                    _ => own.get(&id).copied().unwrap_or(Look::Number),
                });
            }
            _ => {}
        }
        None
    }).collect()
}

/// What a format such as "0.000", "mm:ss.0" or "dd/mm/yyyy" shows.
fn look(code: &str) -> Look {
    // Words in quotes, colours and currencies in brackets, and letters after a backslash say nothing.
    let (mut plain, mut quoted, mut all) = (String::new(), false, code.chars().peekable());
    while let Some(c) = all.next() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '\\' | '_' | '*' => _ = all.next(),
            '[' => {
                let word: String = all.by_ref().take_while(|c| *c != ']').collect();
                if word.chars().all(|c| matches!(c.to_ascii_lowercase(), 'h' | 'm' | 's')) {
                    plain.push_str(&word);
                }
            }
            c => plain.push(c.to_ascii_lowercase()),
        }
    }
    if plain.contains("general") {
        Look::Number
    } else if plain.contains(['d', 'y']) {
        Look::Date
    } else if plain.contains(['h', 's']) {
        Look::Time
    } else {
        Look::Number
    }
}

/// The name of every sheet, and whether it holds no trace. An error when none does.
pub fn sheets(z: &Zip) -> Result<Vec<(String, bool)>, ReadError> {
    let mut book = Book::open(z)?;
    let mut why = None;
    let mut out = vec![];
    for k in 0..book.sheets.len() {
        let read = book.run(z, k, GLANCE, None);
        out.push((book.sheets[k].name.clone(), read.is_err()));
        why = why.or(read.err());
    }
    match why {
        Some(e) if out.iter().all(|s| s.1) => Err(if out.len() == 1 { e } else { ReadError::NotThisFormat(format!("none of the {} sheets of this workbook holds columns of time and signal", out.len())) }),
        _ => Ok(out),
    }
}

pub fn read(z: &Zip, k: usize, unit: Option<&str>) -> Result<Read, ReadError> {
    let mut book = Book::open(z)?;
    if k >= book.sheets.len() {
        return Err(ReadError::NotThisFormat(format!("this workbook has {} sheets", book.sheets.len())));
    }
    let mut run = book.run(z, k, usize::MAX, unit)?;
    run.format = "Excel workbook";
    if run.sample.is_empty() && book.sheets.len() > 1 {
        run.sample = book.sheets[k].name.clone();
    }
    if !book.hidden.is_empty() {
        run.notes.push(format!("Not shown, because they are hidden in the workbook: {}.", listed(&book.hidden)));
    }
    Ok(run)
}
