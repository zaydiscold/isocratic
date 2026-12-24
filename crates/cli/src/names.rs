//! Amounts and units in the names people give their runs. The page reads names by the same rules
//! (`apps/web/names.js`), and one list of names tests both (`apps/web/test/names.json`).

/// How many of the first unit in its family one of these is. Only units in one family convert.
const FAMILIES: [&[(&str, f64)]; 6] = [
    &[("pg/mL", 1e-6), ("ng/L", 1e-6), ("ng/mL", 1e-3), ("µg/L", 1e-3), ("µg/dL", 1e-2), ("mg/L", 1.0), ("µg/mL", 1.0), ("ng/µL", 1.0), ("mg/dL", 10.0), ("g/L", 1e3), ("mg/mL", 1e3), ("µg/µL", 1e3), ("g/dL", 1e4)],
    &[("ppt", 1e-6), ("ppb", 1e-3), ("ppm", 1.0)],
    &[("pM", 1e-6), ("pmol/L", 1e-6), ("nM", 1e-3), ("nmol/L", 1e-3), ("pmol/mL", 1e-3), ("µM", 1.0), ("µmol/L", 1.0), ("nmol/mL", 1.0), ("mM", 1e3), ("mmol/L", 1e3), ("µmol/mL", 1e3), ("mol/L", 1e6)],
    &[("ng/kg", 1e-6), ("ng/g", 1e-3), ("µg/kg", 1e-3), ("mg/kg", 1.0), ("µg/g", 1.0), ("ng/mg", 1.0), ("mg/g", 1e3), ("g/kg", 1e3), ("µg/mg", 1e3)],
    &[("pg", 1e-6), ("ng", 1e-3), ("µg", 1.0), ("mg", 1e3)],
    &[("pmol", 1e-6), ("nmol", 1e-3), ("µmol", 1.0), ("mmol", 1e3)],
];

fn known(u: String) -> Option<String> { FAMILIES.iter().any(|f| f.iter().any(|x| x.0 == u)).then_some(u) }

/// Whether two amounts say the same thing, such as 1 mg/L and 1000 ng/mL.
fn alike(a: (f64, &str), b: (f64, &str)) -> bool {
    if a.1 == b.1 { return a.0 == b.0 }
    let size = |f: &[(&str, f64)], u: &str| f.iter().find(|x| x.0 == u).map(|x| x.1);
    FAMILIES.iter().find_map(|f| Some((size(f, a.1)?, size(f, b.1)?))).is_some_and(|(x, y)| (a.0 * x - b.0 * y).abs() <= 1e-9 * (b.0 * y).abs())
}

/// "1,000" is a thousand and "31,25" is thirty-one and a quarter. "1.234,5" and "1,234.5" both work.
pub fn number(text: &str) -> Option<f64> {
    let mut t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let grouped = |by: char, least: usize| {
        let p: Vec<&str> = t.split(by).collect();
        p.len() > least && (1..=3).contains(&p[0].len()) && !p[0].starts_with('0') && p[1..].iter().all(|x| x.len() == 3) && p.iter().all(|x| x.chars().all(|c| c.is_ascii_digit()))
    };
    let (thousands, points) = (grouped(',', 1), grouped('.', 2));
    t = match (t.rfind(','), t.rfind('.')) {
        (Some(c), Some(p)) if c > p => t.replace('.', "").replacen(',', ".", 1),
        (Some(_), Some(_)) => t.replace(',', ""),
        (Some(_), None) if thousands => t.replace(',', ""),
        (Some(_), None) => t.replacen(',', ".", 1),
        (None, Some(_)) if points => t.replace('.', ""),
        _ => t,
    };
    let sound = t.chars().all(|c| c.is_ascii_digit() || c == '.') && t.chars().filter(|c| *c == '.').count() < 2 && t.chars().any(|c| c.is_ascii_digit());
    if sound { t.parse().ok().filter(|v: &f64| v.is_finite()) } else { None }
}

// Units -----------------------------------------------------------------

fn gap(c: char) -> bool { c.is_whitespace() || c == '_' || c == '-' }
fn slash(c: char) -> bool { matches!(c, '/' | '∕' | '⁄' | '／') }
fn past(t: &str, f: impl Fn(char) -> bool) -> &str { t.trim_start_matches(f) }
/// The letters a text starts with, and what comes after them.
fn word(t: &str) -> (&str, &str) { t.split_at(t.find(|c: char| !c.is_alphabetic()).unwrap_or(t.len())) }
fn prefix(p: &str) -> &str { match p { "mc" | "u" | "μ" | "µ" => "µ", _ => p } }

/// A volume or a weight that something is divided by, as one whole word.
fn below(t: &str) -> Option<(String, &str)> {
    let (w, rest) = word(t);
    let w = w.to_lowercase();
    if ["liter", "liters", "litre", "litres"].contains(&w.as_str()) { return Some(("L".into(), rest)) }
    let (what, end) = [("L", 'l'), ("g", 'g')].into_iter().find(|x| w.ends_with(x.1))?;
    let p = &w[..w.len() - end.len_utf8()];
    ["", "mc", "p", "n", "u", "µ", "μ", "m", "d", "k"].contains(&p).then(|| (format!("{}{what}", prefix(p)), rest))
}

/// "/L", ": L", " per L".
fn per(t: &str) -> Option<String> {
    let near = past(t, char::is_whitespace);
    if let Some(c) = near.chars().next().filter(|c| slash(*c) || *c == ':') { return below(past(&near[c.len_utf8()..], char::is_whitespace)).map(|x| x.0) }
    let (w, rest) = word(past(t, gap));
    let next = past(rest, gap);
    (t.starts_with(gap) && ["per", "pro", "par", "por"].contains(&w.to_lowercase().as_str()) && next.len() < rest.len()).then(|| below(next))?.map(|x| x.0)
}

/// " L-1", "·L^-1", " mL⁻¹".
fn power(t: &str) -> Option<String> {
    let (unit, rest) = below(past(t, |c| c.is_whitespace() || "_.·⋅•*×-".contains(c)))?;
    let rest = past(rest, |c| c.is_whitespace() || c == '_');
    let rest = past(rest.strip_prefix('^').unwrap_or(rest), |c| c.is_whitespace() || c == '(' || c == '{');
    let sign = rest.chars().next().filter(|c| "-−–‐‑⁻".contains(*c))?;
    let one = past(&rest[sign.len_utf8()..], char::is_whitespace);
    let after = one.strip_prefix(['1', '¹'])?;
    // "L-10" and "L-1.5" are no powers.
    (!past(after, |c| c == '.' || c == ',').starts_with(|c: char| c.is_ascii_digit())).then_some(unit)
}

/// Something is divided by, and it is not a volume or a weight that could be read.
fn open(t: &str) -> bool {
    let near = past(t, char::is_whitespace);
    if near.starts_with(slash) { return true }
    if near.strip_prefix(':').is_some_and(|r| r.starts_with(|c: char| !c.is_whitespace())) { return true }
    if !t.starts_with(gap) { return false }
    let (w, rest) = word(past(t, gap));
    let (w, next) = (w.to_lowercase(), past(rest, gap));
    ["per", "pro", "par", "por", "in"].contains(&w.as_str()) && next.len() < rest.len() && !next.is_empty()
        || ["g", "mcg", "pg", "ng", "ug", "µg", "μg", "mg", "kg"].contains(&w.as_str())
}

enum Unit { Said(String), Unsure }

/// The unit a text starts with, or that it could mean two things.
fn unit(t: &str, loud: bool) -> Option<Unit> {
    let or_unsure = |u: Option<String>| Some(u.map_or(Unit::Unsure, Unit::Said));
    let (w, _) = word(t);
    let low = w.to_lowercase();
    if ["ppm", "ppb", "ppt"].contains(&low.as_str()) { return Some(Unit::Said(low)) }
    if let Some(p) = w.strip_suffix('M').filter(|p| ["p", "n", "u", "m", "µ", "μ"].contains(p)) { return Some(Unit::Said(format!("{}M", prefix(p)))) }
    // The letters keep their length in lower case, all of them being of the Latin or Greek kind.
    let (p, what) = ["mc", "p", "n", "u", "µ", "μ", "m", ""].into_iter().find_map(|p| { let r = low.strip_prefix(p)?; ["g", "mol"].into_iter().find(|x| r.starts_with(x)).map(|x| (p, x)) })?;
    let (first, rest) = t.split_at_checked(p.len() + what.len())?;
    let top = format!("{}{what}", prefix(p));
    if let Some(b) = per(rest).or_else(|| power(rest)) { return or_unsure(known(format!("{top}/{b}"))) }
    let near = past(rest, gap);
    if let Some((b, after)) = below(near).filter(|x| ["L", "mL", "µL", "dL"].contains(&x.0.as_str()) && !word(near).0.to_lowercase().starts_with("lit")) {
        // "mg L5" may be lot 5, and "mg L-tyrosine" is a weight of tyrosine.
        let alone = b == "L" && (after.starts_with(|c: char| c.is_ascii_digit())
            || rest[..rest.len() - near.len()].contains(char::is_whitespace) && after.strip_prefix('-').is_some_and(|r| r.starts_with(|c: char| c.is_alphabetic() || c.is_ascii_digit())));
        return or_unsure(known(format!("{top}/{b}")).filter(|_| !alone));
    }
    if open(rest) { return Some(Unit::Unsure) }
    // "5 Mg" may be magnesium. A weight by itself has to be written like one.
    if rest.starts_with(char::is_alphabetic) || !(loud || !p.is_empty() && first.to_lowercase() == first) { return None }
    known(top).map(Unit::Said)
}

// Amounts ---------------------------------------------------------------

/// The digits that start at `i`, with gaps between thousands: "1 000", "31,25".
fn digits(c: &[char], i: usize) -> usize {
    let run = |from: usize| c[from.min(c.len())..].iter().take_while(|x| x.is_ascii_digit()).count();
    let first = run(i);
    if (1..=3).contains(&first) {
        for gaps in [&['\u{a0}', '\u{2009}', '\u{202f}'][..], &[' ']] {
            let mut end = i + first;
            while c.get(end).is_some_and(|x| gaps.contains(x)) && run(end + 1) == 3 && (gaps.len() > 1 || c[end + 1..end + 4] == ['0'; 3]) { end += 4 }
            if end > i + first { return end }
        }
    }
    let start = i + usize::from(first == 0);
    start + c[start..].iter().take_while(|x| x.is_ascii_digit() || **x == '.' || **x == ',').count()
}

struct Found { amount: f64, unit: Option<String>, text: String }

/// Every amount in a name, in order: a number and the unit after it.
fn amounts(name: &str) -> Vec<Found> {
    let (c, loud) = (name.chars().collect::<Vec<char>>(), !name.chars().any(char::is_lowercase));
    let (mut out, mut i) = (vec![], 0);
    while i < c.len() {
        let digit = |k: usize| c.get(k).is_some_and(char::is_ascii_digit);
        let before = |k: usize| i.checked_sub(k).map(|k| c[k]);
        let starts = digit(i) || (c[i] == '.' || c[i] == ',') && digit(i + 1);
        // Digits after a single letter are a code, such as B12 or C18. "1/10 ppm" is not ten.
        let code = before(1).is_some_and(|x| x.is_ascii_digit() || x == '.' || x == ',' || x.is_alphabetic() && !before(2).is_some_and(char::is_alphabetic))
            || before(1).is_some_and(|x| x == '/' || x == ':') && before(2).is_some_and(|x| x.is_ascii_digit());
        if !starts || code { i += 1; continue }
        let end = digits(&c, i);
        let said: String = c[i..end].iter().collect::<String>().trim_end_matches(['.', ',']).into();
        // A unit and what it is per are short, so a hostile name costs little.
        let rest: String = c[i + said.chars().count()..].iter().take(80).collect();
        let near = past(&rest, gap);
        if let (Some(u), Some(amount)) = (unit(near, loud), number(&said)) {
            let mut words = near.split_whitespace();
            let mut text = format!("{said} {}", words.next().unwrap_or(""));
            if let (Some(p @ ("per" | "in")), Some(what)) = (words.next(), words.next()) { text += &format!(" {p} {what}") }
            out.push(Found { amount, unit: match u { Unit::Said(u) => Some(u), Unit::Unsure => None }, text });
        }
        i = end;
    }
    out
}

/// What a name says about an amount.
#[derive(Default)]
pub struct Dose {
    pub amount: Option<(f64, String)>,
    /// It holds an amount in a unit no plain weight has, which is what standards are named by.
    pub strength: bool,
    /// The words that hold an amount that could not be told.
    pub doubt: Option<String>,
}

/// A bare weight counts only where the name also says standard or check (`named`). Two different
/// amounts are none.
pub fn dose(stem: &str, named: bool) -> Dose {
    let all = amounts(stem);
    let bare = |u: &str| ["pg", "ng", "µg", "mg", "pmol", "nmol", "µmol", "mmol"].contains(&u);
    let clear: Vec<(f64, &str)> = all.iter().filter_map(|x| Some((x.amount, x.unit.as_deref()?))).collect();
    let parts: Vec<(f64, &str)> = clear.iter().filter(|x| !bare(x.1)).copied().collect();
    let pick = match parts.first() {
        Some(p) => parts.iter().all(|x| alike(*x, *p)).then_some(*p),
        None => clear.first().copied().filter(|_| named && all.len() == clear.len()),
    };
    let doubt = pick.is_none().then(|| all.iter().find(|x| x.unit.is_none()).or(all.first().filter(|_| named || !parts.is_empty())).map(|x| x.text.clone())).flatten();
    Dose { amount: pick.map(|p| (p.0, p.1.to_string())), strength: !parts.is_empty(), doubt }
}
