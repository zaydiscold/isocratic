//! A small writer for Excel workbooks: a zip of XML parts, with formulas that carry their results.
use std::fmt::Write;

/// What a workbook may hold at most, by its own rules.
const ROWS: usize = 1_048_576;
const TEXT: usize = 32_767;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Style {
    #[default]
    Plain,
    Head,
    /// Three places.
    Three,
    /// Two places, for percentages.
    Two,
    Title,
}

#[derive(Clone, Debug)]
pub enum Cell {
    Empty,
    /// Always shown as text, whatever it starts with.
    Text(String, Style),
    Number(f64, Style),
    /// The formula, without "=", and what it comes to.
    Formula(String, Option<f64>, Style),
}

impl From<&str> for Cell {
    fn from(s: &str) -> Cell {
        if s.is_empty() { Cell::Empty } else { Cell::Text(s.into(), Style::Plain) }
    }
}
impl From<String> for Cell {
    fn from(s: String) -> Cell {
        s.as_str().into()
    }
}
impl From<Option<f64>> for Cell {
    fn from(v: Option<f64>) -> Cell {
        v.map_or(Cell::Empty, |v| Cell::Number(v, Style::Three))
    }
}

pub fn head(names: &[&str]) -> Vec<Cell> {
    names.iter().map(|n| Cell::Text(n.to_string(), Style::Head)).collect()
}

#[derive(Default)]
pub struct Sheet {
    pub name: &'static str,
    /// Rows that stay in place while the rest scrolls.
    pub frozen: usize,
    pub rows: Vec<Vec<Cell>>,
}

/// The letters of a column, from 0.
pub fn column(mut n: usize) -> String {
    let mut s = vec![];
    loop {
        s.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// Text for XML. Leaves out what XML cannot hold, and keeps Excel from reading `_x0041_` as a letter.
fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let code = |i: usize| s.as_bytes().get(i..i + 7).is_some_and(|w| w[0] == b'_' && w[1] == b'x' && w[6] == b'_' && w[2..6].iter().all(u8::is_ascii_hexdigit));
    let mut units = 0;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > TEXT {
            break;
        }
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '_' if code(i) => out += "_x005F_",
            '\t' | '\n' => out.push(c),
            '\r' => out.push('\n'),
            c if (c as u32) < 0x20 || (0x7F..0xA0).contains(&(c as u32)) || matches!(c as u32 & 0xFFFE, 0xFFFE) => {}
            c => out.push(c),
        }
    }
    out
}

fn sheet(s: &Sheet) -> Result<String, String> {
    if s.rows.len() > ROWS {
        return Err(format!("{} would need {} rows, and a sheet holds {ROWS}", s.name, s.rows.len()));
    }
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">");
    if s.frozen > 0 {
        let _ = write!(x, "<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"{0}\" topLeftCell=\"A{1}\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>", s.frozen, s.frozen + 1);
    }
    let wide = s.rows.iter().map(Vec::len).max().unwrap_or(0);
    if wide > 0 {
        x += "<cols>";
        for c in 0..wide {
            // Titles may run over their neighbours. Everything else sets the width.
            let most = s.rows.iter().take(2000).filter_map(|r| r.get(c)).map(|v| match v { Cell::Text(t, k) if *k != Style::Title => t.chars().count(), Cell::Empty | Cell::Text(..) => 0, Cell::Number(n, Style::Plain) if n.fract() == 0.0 => 6, Cell::Number(_, Style::Plain) | Cell::Formula(.., Style::Plain) => 12, _ => 9 }).max().unwrap_or(0);
            let _ = write!(x, "<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", c + 1, most.clamp(7, 48) + 2);
        }
        x += "</cols>";
    }
    x += "<sheetData>";
    for (i, row) in s.rows.iter().enumerate() {
        let _ = write!(x, "<row r=\"{}\">", i + 1);
        for (c, v) in row.iter().enumerate() {
            let at = format!("{}{}", column(c), i + 1);
            let _ = match v {
                Cell::Empty => Ok(()),
                Cell::Text(t, k) => write!(x, "<c r=\"{at}\" s=\"{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", *k as u8, escaped(t)),
                Cell::Number(n, k) if n.is_finite() => write!(x, "<c r=\"{at}\" s=\"{}\"><v>{n:e}</v></c>", *k as u8),
                Cell::Number(..) => Ok(()),
                Cell::Formula(f, n, k) => {
                    let n = n.filter(|n| n.is_finite()).map(|n| format!("<v>{n:e}</v>")).unwrap_or_default();
                    write!(x, "<c r=\"{at}\" s=\"{}\"><f>{}</f>{n}</c>", *k as u8, escaped(f))
                }
            };
        }
        x += "</row>";
    }
    x += "</sheetData></worksheet>";
    Ok(x)
}

const STYLES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
<numFmts count=\"1\"><numFmt numFmtId=\"164\" formatCode=\"0.000\"/></numFmts>\
<fonts count=\"3\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"14\"/><name val=\"Calibri\"/></font></fonts>\
<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
<borders count=\"2\"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top/><bottom style=\"thin\"><color indexed=\"64\"/></bottom><diagonal/></border></borders>\
<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
<cellXfs count=\"5\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>\
<xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"1\" xfId=\"0\" applyFont=\"1\" applyBorder=\"1\"/>\
<xf numFmtId=\"164\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>\
<xf numFmtId=\"2\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>\
<xf numFmtId=\"0\" fontId=\"2\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/></cellXfs>\
<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>";

/// The bytes of a workbook with these sheets.
pub fn workbook(sheets: &[Sheet]) -> Result<Vec<u8>, String> {
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PACK: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
    const KIND: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.";
    let start = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    let (mut types, mut list, mut links) = (String::new(), String::new(), String::new());
    for (i, s) in sheets.iter().enumerate() {
        let n = i + 1;
        let _ = write!(types, "<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"{KIND}worksheet+xml\"/>");
        let _ = write!(list, "<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>", escaped(s.name));
        let _ = write!(links, "<Relationship Id=\"rId{n}\" Type=\"{REL}/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>");
    }
    let _ = write!(links, "<Relationship Id=\"rId{}\" Type=\"{REL}/styles\" Target=\"styles.xml\"/>", sheets.len() + 1);
    let mut parts = vec![
        ("[Content_Types].xml".to_string(), format!("{start}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"{KIND}sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"{KIND}styles+xml\"/>{types}</Types>")),
        ("_rels/.rels".into(), format!("{start}<Relationships xmlns=\"{PACK}\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        // A program that opens this works every formula out again. The stored results serve those that do not.
        ("xl/workbook.xml".into(), format!("{start}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{REL}\"><sheets>{list}</sheets><calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/></workbook>")),
        ("xl/_rels/workbook.xml.rels".into(), format!("{start}<Relationships xmlns=\"{PACK}\">{links}</Relationships>")),
        ("xl/styles.xml".into(), STYLES.into()),
    ];
    for (i, s) in sheets.iter().enumerate() {
        parts.push((format!("xl/worksheets/sheet{}.xml", i + 1), sheet(s)?));
    }
    zip(&parts)
}

fn crc32(b: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        *t = (0..8).fold(i as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 });
    }
    !b.iter().fold(!0u32, |c, v| table[((c ^ *v as u32) & 255) as usize] ^ c >> 8)
}

/// A zip archive. Every part gets the same date, so the same project always gives the same bytes.
fn zip(parts: &[(String, String)]) -> Result<Vec<u8>, String> {
    let (mut out, mut list) = (vec![], vec![]);
    let small = |n: usize| u32::try_from(n).map_err(|_| "the workbook would be too large".to_string());
    for (name, body) in parts {
        let packed = miniz_oxide::deflate::compress_to_vec(body.as_bytes(), 6);
        let at = small(out.len())?;
        // Version, flags, deflate, midnight on 1 January 1980, checksum, sizes, length of the name.
        let mut common = vec![20, 0, 0, 0, 8, 0, 0, 0, 0x21, 0];
        for v in [crc32(body.as_bytes()), small(packed.len())?, small(body.len())?] {
            common.extend(v.to_le_bytes());
        }
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(packed);
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&common);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (from, len, n) = (small(out.len())?, small(list.len())?, parts.len() as u16);
    out.extend(list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend(len.to_le_bytes());
    out.extend(from.to_le_bytes());
    out.extend([0, 0]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        // The check value of CRC-32, from its specification.
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!([0, 25, 26, 51, 52, 701, 702].map(column), ["A", "Z", "AA", "AZ", "BA", "ZZ", "AAA"]);
        assert_eq!(escaped("a<b>&\"\u{1}\u{FFFF}_x0041_ _x"), "a&lt;b&gt;&amp;&quot;_x005F_x0041_ _x");
        assert_eq!(escaped(&"é".repeat(40_000)).chars().count(), TEXT);
    }
}
