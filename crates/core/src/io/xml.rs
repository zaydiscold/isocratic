//! Just enough XML for the lists that instrument software keeps beside its traces.

/// Every element with this name, from its opening mark to its closing one. Elements of one name are
/// taken not to hold each other.
pub fn each<'a>(x: &'a str, tag: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut at = 0;
    std::iter::from_fn(move || loop {
        let from = at + x.get(at..)?.find(&open)?;
        let after = from + open.len();
        at = after;
        match x.as_bytes().get(after)? {
            b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n' => {}
            _ => continue,
        }
        let head = after + end(&x[after..])? + 1;
        let to = if x[..head].ends_with("/>") { head } else { head + x[head..].find(&close)? + close.len() };
        at = to;
        return Some(&x[from..to]);
    })
}

/// Where a mark ends. A value in quotes may hold a ">" of its own.
pub(super) fn end(x: &str) -> Option<usize> {
    let mut quote = None;
    let shut = x.bytes().position(|c| match quote {
        Some(q) => {
            quote = quote.filter(|_| c != q);
            false
        }
        None => {
            quote = Some(c).filter(|c| matches!(c, b'"' | b'\''));
            c == b'>'
        }
    });
    shut.or_else(|| x.find('>'))
}

/// What stands inside an element that `each` gave.
pub fn inner(e: &str) -> &str {
    let from = end(e).map_or(0, |i| i + 1);
    &e[from..e.rfind("</").filter(|i| *i >= from).unwrap_or(from)]
}

/// The text of the first element with this name. Nothing when it is missing or empty.
pub fn text(x: &str, tag: &str) -> Option<String> {
    let e = each(x, tag).next()?;
    Some(plain(inner(e).trim())).filter(|t| !t.is_empty())
}

pub fn number(x: &str, tag: &str) -> Option<f64> {
    text(x, tag)?.parse().ok().filter(|v: &f64| v.is_finite())
}

/// An attribute of the element this text starts with.
pub fn attribute(e: &str, name: &str) -> Option<String> {
    let head = &e[..end(e)?];
    let from = head.match_indices(name).map(|m| m.0).find(|i| head[..*i].ends_with([' ', '\t', '\r', '\n']) && ["=\"", "='"].iter().any(|q| head[i + name.len()..].starts_with(q)))? + name.len() + 2;
    Some(plain(&head[from..from + head[from..].find(&head[from - 1..from])?]))
}

pub(super) fn plain(s: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let name = rest[1..].split(';').next().filter(|n| n.len() < rest.len() - 1).unwrap_or("");
        let said = match name {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "amp" => Some('&'),
            n => n.strip_prefix('#').and_then(|n| match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok(), None => n.parse().ok() }).and_then(char::from_u32),
        };
        match said {
            // Names are shown on one line.
            Some('\n') => out.push(' '),
            Some('\r') => {}
            Some(c) => out.push(c),
            None => {
                out.push('&');
                rest = &rest[1..];
                continue;
            }
        }
        rest = &rest[name.len() + 2..];
    }
    out + rest
}

/// The text of a file, with or without a byte order mark.
pub fn decode(b: &[u8]) -> String {
    told(super::chemstation_report::decode(b).trim_start_matches('\u{feff}').to_string())
}

/// The same XML without its comments, and with text that was marked as text written the usual way.
pub(super) fn told(x: String) -> String {
    const TEXT: &str = "<![CDATA[";
    if !x.contains("<!--") && !x.contains(TEXT) {
        return x;
    }
    let (mut out, mut rest) = (String::with_capacity(x.len()), x.as_str());
    while let Some(i) = rest.find("<!") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.split_once("-->").map_or("", |r| r.1);
        } else if let Some(r) = rest.strip_prefix(TEXT) {
            let (text, after) = r.split_once("]]>").unwrap_or((r, ""));
            out.push_str(&text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"));
            rest = after;
        } else {
            out.push_str("<!");
            rest = &rest[2..];
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_are_found_whole() {
        let x = "<A k=\"1\"><Name>B &amp; C</Name></A><Ab>no</Ab><A/><A>x</A>";
        let all: Vec<&str> = each(x, "A").collect();
        assert_eq!(all, ["<A k=\"1\"><Name>B &amp; C</Name></A>", "<A/>", "<A>x</A>"]);
        assert_eq!((text(all[0], "Name").as_deref(), attribute(all[0], "k").as_deref()), (Some("B & C"), Some("1")));
        assert_eq!((inner(all[1]), inner(all[2]), text(x, "None")), ("", "x", None));
        assert_eq!(plain("&#181;AU &#xB5; &amp;lt; a&b &#x110000; &#xA;c&"), "\u{b5}AU \u{b5} &lt; a&b &#x110000;  c&");
        let y = told("<!-- <A k=\"no\"/> --><A name='x > y'\n\tk = \"2\" k=\"it's\"><![CDATA[a < b & c]]></A><!-- open".into());
        let a: Vec<&str> = each(&y, "A").collect();
        assert_eq!((a.len(), attribute(a[0], "name").as_deref(), attribute(a[0], "k").as_deref(), plain(inner(a[0])).as_str()), (1, Some("x > y"), Some("it's"), "a < b & c"));
        // Cut short in every place, it ends and does not panic.
        for n in 0..x.len() {
            assert!(each(&x[..n], "A").count() <= 3);
        }
    }
}
