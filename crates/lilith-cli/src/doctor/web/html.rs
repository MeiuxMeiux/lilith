//! A small start-tag scanner: enough to read <title>, <meta>, <link> and <img> from a
//! page without an HTML parser dependency. Comments are skipped; attribute names are
//! lowercased; values get the five basic entities decoded.

pub type Attrs = Vec<(String, String)>;

pub fn attr<'a>(t: &'a Attrs, key: &str) -> Option<&'a str> {
    t.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

pub fn strip_comments(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find("<!--") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find("-->").map_or("", |j| &rest[i + j + 3..]);
    }
    out.push_str(rest);
    out
}

/// Attributes of every `<name ...>` start tag, in document order.
pub fn tags(html: &str, name: &str) -> Vec<Attrs> {
    let html = strip_comments(html);
    let lower = html.to_ascii_lowercase();
    let open = format!("<{name}");
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = lower[at..].find(&open) {
        let start = at + i + open.len();
        at = start;
        match lower.as_bytes().get(start) {
            Some(b) if b.is_ascii_whitespace() || *b == b'>' || *b == b'/' => {}
            _ => continue,
        }
        let (attrs, end) = parse_attrs(&html[start..]);
        out.push(attrs);
        at = start + end;
    }
    out
}

/// Text of the first <title>, trimmed; None when absent or empty.
pub fn title(html: &str) -> Option<String> {
    let html = strip_comments(html);
    let lower = html.to_ascii_lowercase();
    let i = lower.find("<title")?;
    let open_end = i + lower[i..].find('>')? + 1;
    let close = open_end + lower[open_end..].find("</title")?;
    let t = decode(html[open_end..close].trim());
    (!t.is_empty()).then_some(t)
}

fn decode(v: &str) -> String {
    v.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Parse attributes up to the closing `>`; returns them and the byte offset past it.
fn parse_attrs(s: &str) -> (Attrs, usize) {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        if i >= b.len() || b[i] == b'>' {
            return (out, (i + 1).min(b.len()));
        }
        let k0 = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let key = s[k0..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut val = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            let (v0, v1, next) = match b.get(i) {
                Some(q @ (b'"' | b'\'')) => {
                    let end = s[i + 1..].find(*q as char).map_or(b.len(), |j| i + 1 + j);
                    (i + 1, end, (end + 1).min(b.len()))
                }
                _ => {
                    let mut j = i;
                    while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                        j += 1;
                    }
                    (i, j, j)
                }
            };
            val = decode(&s[v0..v1]);
            i = next;
        }
        if !key.is_empty() {
            out.push((key, val));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_tags_attrs_titles_and_skips_comments() {
        let h = r#"<html><TITLE> Nocturne &amp; co </TITLE><!-- <img src="no.png"> -->
<img src=a.png alt='x y'><imgx src="z"><IMG SRC="b.png"/><meta property="og:url" content="https://n.example/">"#;
        let imgs = tags(h, "img");
        assert_eq!(imgs.len(), 2);
        assert_eq!(attr(&imgs[0], "src"), Some("a.png"));
        assert_eq!(attr(&imgs[0], "alt"), Some("x y"));
        assert_eq!(attr(&imgs[1], "src"), Some("b.png"));
        assert_eq!(title(h).as_deref(), Some("Nocturne & co"));
        assert_eq!(title("<title> </title>"), None);
        let m = tags(h, "meta");
        assert_eq!(attr(&m[0], "content"), Some("https://n.example/"));
    }
}
