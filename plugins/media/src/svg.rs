//! SVG sanitizer: conservative by refusal. Comments and processing instructions are
//! stripped; anything that can run, fetch, or hide a payload is refused outright
//! (scripts, foreign content, animation, event handlers, non-fragment links, entities).
//! Served SVG also carries a sandbox CSP, so this is one of two walls.

use crate::{Error, Result};

const BAD_TAGS: &[&str] = &[
    "<script",
    "<foreignobject",
    "<iframe",
    "<embed",
    "<object",
    "<audio",
    "<video",
    "<animate",
    "<set",
    "<handler",
    "<listener",
    "<!doctype",
    "<!entity",
    "<![cdata[",
];
const BAD_TOKENS: &[&str] = &["javascript:", "vbscript:", "data:", "@import", "&#", "\\"];

/// Drop `<!-- ... -->` and `<? ... ?>` spans. An unterminated span is refused.
fn strip(s: &str) -> Result<String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    loop {
        let c = rest.find("<!--");
        let p = rest.find("<?");
        let (at, open, close) = match (c, p) {
            (Some(c), Some(p)) if p < c => (p, "<?", "?>"),
            (Some(c), _) => (c, "<!--", "-->"),
            (None, Some(p)) => (p, "<?", "?>"),
            (None, None) => break,
        };
        out.push_str(&rest[..at]);
        let tail = &rest[at + open.len()..];
        let end = tail.find(close).ok_or(Error::Svg("unterminated comment"))?;
        rest = &tail[end + close.len()..];
    }
    out.push_str(rest);
    Ok(out)
}

/// True if `l` (lowercased) has an `on<letters>=` attribute.
fn has_handler(l: &str) -> bool {
    let b = l.as_bytes();
    (1..b.len().saturating_sub(2)).any(|i| {
        let lead = matches!(b[i - 1], b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'"' | b'\'');
        if !lead || &b[i..i + 2] != b"on" {
            return false;
        }
        let mut j = i + 2;
        let name = j;
        while j < b.len() && b[j].is_ascii_alphabetic() {
            j += 1;
        }
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        j > name && j < b.len() && b[j] == b'='
    })
}

/// Every `needle` occurrence must be followed (after `=`, quotes, spaces) by `#`.
fn fragments_only(squeezed: &str, needle: &str) -> bool {
    squeezed.match_indices(needle).all(|(i, _)| {
        let tail = squeezed[i + needle.len()..].trim_start_matches(['=', '"', '\'', '(']);
        tail.starts_with('#')
    })
}

/// `lower` with every element prefix dropped (`<x:script` -> `<script`, `< / x:a` -> `</a`),
/// so a namespace-prefixed element cannot slip past the tag list. Runs before whitespace
/// is squeezed, so an attribute like `xmlns:x` is never mistaken for a prefix.
fn unprefixed(lower: &str) -> String {
    let mut out = String::with_capacity(lower.len());
    let mut rest = lower;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..=at]);
        rest = rest[at + 1..].trim_start();
        if let Some(r) = rest.strip_prefix('/') {
            out.push('/');
            rest = r.trim_start();
        }
        let name = rest
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.')))
            .unwrap_or(rest.len());
        if name > 0 && rest[name..].starts_with(':') {
            rest = &rest[name + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// Sanitize `bytes` as SVG: UTF-8 only, comments and PIs stripped, hazards refused.
pub fn sanitize(bytes: &[u8]) -> Result<Vec<u8>> {
    let s = std::str::from_utf8(bytes).map_err(|_| Error::Svg("not UTF-8"))?;
    let clean = strip(s)?;
    let lower = clean.to_ascii_lowercase();
    let squeezed: String = unprefixed(&lower)
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect();
    if !squeezed.contains("<svg") {
        return Err(Error::Svg("no svg root"));
    }
    if BAD_TAGS.iter().any(|t| squeezed.contains(t)) {
        return Err(Error::Svg("active or foreign element"));
    }
    if BAD_TOKENS.iter().any(|t| squeezed.contains(t)) {
        return Err(Error::Svg("script url, data url, import or escape"));
    }
    if has_handler(&lower) {
        return Err(Error::Svg("event handler attribute"));
    }
    if !fragments_only(&squeezed, "href") || !fragments_only(&squeezed, "url(") {
        return Err(Error::Svg("link outside the document"));
    }
    Ok(clean.into_bytes())
}
