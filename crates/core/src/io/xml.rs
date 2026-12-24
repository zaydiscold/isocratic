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
        let head = after + x[after..].find('>')? + 1;
        let to = if x[..head].ends_with("/>") { head } else { head + x[head..].find(&close)? + close.len() };
        at = to;
        return Some(&x[from..to]);
    })
}

/// What stands inside an element that `each` gave.
pub fn inner(e: &str) -> &str {
    let from = e.find('>').map_or(0, |i| i + 1);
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
    let head = &e[..e.find('>')?];
    let from = head.find(&format!(" {name}=\""))? + name.len() + 3;
    Some(plain(&head[from..from + head[from..].find('"')?]))
}

pub(super) fn plain(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#xA;", " ").replace("&#xD;", "").replace("&amp;", "&")
}

/// The text of a file, with or without a byte order mark.
pub fn decode(b: &[u8]) -> String {
    super::chemstation_report::decode(b).trim_start_matches('\u{feff}').to_string()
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
        // Cut short in every place, it ends and does not panic.
        for n in 0..x.len() {
            assert!(each(&x[..n], "A").count() <= 3);
        }
    }
}
