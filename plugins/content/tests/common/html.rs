//! HTML output checker for the block fuzz test: only the renderer's own tags and
//! attributes, no stray quotes or '>' in text, no URL that leaves the origin.

const TAGS: &[&str] = &[
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "img",
    "a",
    "span",
    "div",
    "ul",
    "ol",
    "li",
    "blockquote",
    "footer",
    "strong",
    "em",
    "u",
    "s",
    "code",
    "pre",
    "section",
    "iframe",
];
const ATTRS: &[&str] = &[
    "src",
    "alt",
    "loading",
    "class",
    "href",
    "data-island",
    "rel",
    "data-lang",
    "title",
    "sandbox",
    "referrerpolicy",
    "allow",
];
/// The only origin a frame may load (the fuzz allowlist).
const FRAME: &str = "https://video.nocturne.test/embed/";
/// A browser would leave the page's origin or run code: decode, drop tab/newline,
/// then a scheme other than http(s)/mailto, or a network path (`//`, `/\\`, `\\`).
fn url_bad(val: &str) -> bool {
    let v = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#x27;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(val.to_string(), |v, (e, c)| v.replace(e, c));
    let v: String = v
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let v = v
        .to_ascii_lowercase()
        .replace("%2f", "/")
        .replace("%5c", "\\");
    if v.starts_with("//") || v.starts_with('\\') || v.starts_with("/\\") {
        return true;
    }
    let s = v.split(':').next().unwrap_or("");
    let is_scheme = v.contains(':')
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    is_scheme && !matches!(s, "http" | "https" | "mailto")
}

/// Check one tag body (between '<' and '>').
fn tag_ok(t: &str) -> Result<(), String> {
    let t = t.strip_prefix('/').unwrap_or(t);
    let (name, mut rest) = t.split_once(' ').unwrap_or((t, ""));
    if !TAGS.contains(&name) {
        return Err(format!("tag {name:?}"));
    }
    while !rest.is_empty() {
        let (attr, after) = rest.split_once("=\"").ok_or(format!("attr in {t:?}"))?;
        let (val, after) = after.split_once('"').ok_or(format!("value in {t:?}"))?;
        if !ATTRS.contains(&attr) {
            return Err(format!("attr {attr:?}"));
        }
        if name == "iframe" && attr == "src" && !val.starts_with(FRAME) {
            return Err(format!("frame {val:?}"));
        }
        if (attr == "href" || attr == "src") && name != "iframe" && url_bad(val) {
            return Err(format!("url {val:?}"));
        }
        rest = after.strip_prefix(' ').unwrap_or(after);
    }
    Ok(())
}

pub fn check(html: &str) -> Result<(), String> {
    let mut rest = html;
    while let Some(i) = rest.find(['<', '>', '"']) {
        if rest.as_bytes()[i] != b'<' {
            return Err(format!("stray {:?} in text", &rest[i..i + 1]));
        }
        let end = rest[i..].find('>').ok_or("unclosed tag")? + i;
        tag_ok(&rest[i + 1..end])?;
        rest = &rest[end + 1..];
    }
    Ok(())
}
