//! Placeholder text: `{{ name }}` segments, name rules, and the text-twin decoder.

/// A piece of block text: literal or variable lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Lit(String),
    Var(String),
}

/// Variable and template names: `[a-z0-9_-]`, 1..=48 bytes, leading letter.
pub fn name_ok(n: &str) -> bool {
    n.len() <= 48
        && n.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Split `s` into segments. An unterminated or malformed `{{` is an error.
pub fn segments(s: &str) -> Result<Vec<Seg>, String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find("{{") {
        if i > 0 {
            out.push(Seg::Lit(rest[..i].to_string()));
        }
        let after = &rest[i + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| format!("unterminated placeholder in '{s}'"))?;
        let name = after[..end].trim();
        if !name_ok(name) {
            return Err(format!("bad placeholder '{name}'"));
        }
        out.push(Seg::Var(name.to_string()));
        rest = &after[end + 2..];
    }
    if !rest.is_empty() {
        out.push(Seg::Lit(rest.to_string()));
    }
    Ok(out)
}

/// Substitute values directly (used for hrefs, checked after substitution).
pub fn fill(segs: &[Seg], get: impl Fn(&str) -> String) -> String {
    segs.iter()
        .map(|s| match s {
            Seg::Lit(l) => l.clone(),
            Seg::Var(v) => get(v),
        })
        .collect()
}

/// Attribute-safe escape for Rust-checked links (keeps `/` readable for mail clients).
pub fn esc_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Undo minijinja's HTML auto-escape for the text/plain twin and the subject line.
/// `&amp;` goes last so a literal "&amp;lt;" round-trips as typed.
pub fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#x2f;", "/")
        .replace("&amp;", "&")
}

/// One header-safe line: CR, LF and other controls become spaces.
pub fn one_line(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_split_and_reject() {
        let s = segments("Hi {{ name }}!").unwrap();
        assert_eq!(
            s,
            vec![
                Seg::Lit("Hi ".into()),
                Seg::Var("name".into()),
                Seg::Lit("!".into())
            ]
        );
        assert!(segments("{{ name").is_err());
        assert!(segments("{{ a.b }}").is_err());
        assert!(segments("{{ x|safe }}").is_err());
    }

    #[test]
    fn unescape_is_amp_last() {
        assert_eq!(unescape("&amp;lt;b&gt;"), "&lt;b>");
        assert_eq!(one_line("a\r\nBcc: x"), "a  Bcc: x");
    }
}
