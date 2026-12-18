//! External references: tag attributes (quoted or not, any HTML whitespace between them)
//! and CSS `url()` / `@import`. In SVG anything not `#local` is external; elsewhere a
//! fetching attribute, `<link href>`, `url()` or `@import` may not leave the pack origin.

use super::scan_html::{squash, WS};

/// Attributes that make the browser fetch (outside SVG).
const FETCH: &[&str] = &[
    "src",
    "srcset",
    "poster",
    "background",
    "data",
    "action",
    "formaction",
];
/// Attributes that point at something (inside SVG).
const SVG_REF: &[&str] = &["href", "xlink:href", "src"];

/// True if `t` (lowercased markup or CSS) references anything off the pack.
pub(super) fn external_ref(t: &str, svg: bool) -> bool {
    let bad = |v: &str| {
        if svg {
            !squash(v).starts_with('#')
        } else {
            off_origin(v)
        }
    };
    let attr = attrs(t).iter().any(|(tag, name, v)| {
        if svg {
            SVG_REF.contains(&name.as_str()) && bad(v)
        } else if name == "srcset" {
            v.split(',').any(off_origin)
        } else {
            (FETCH.contains(&name.as_str()) || (tag == "link" && name == "href")) && bad(v)
        }
    });
    attr || css_ref(&squash(t), svg)
}

/// `url(...)` or `@import` in squashed text that leaves the pack (or any, in SVG).
fn css_ref(s: &str, svg: bool) -> bool {
    let target = |rest: &str| {
        let rest = rest.strip_prefix("url(").unwrap_or(rest);
        let rest = rest.trim_start_matches(['"', '\'']);
        rest[..rest.find([')', '"', '\'', ';']).unwrap_or(rest.len())].to_string()
    };
    let url = s.match_indices("url(").any(|(i, _)| {
        let v = target(&s[i + 4..]);
        if svg {
            !v.starts_with('#')
        } else {
            off_origin(&v)
        }
    });
    let import = s
        .match_indices("@import")
        .any(|(i, _)| svg || off_origin(&target(&s[i + 7..])));
    url || import
}

/// Protocol-relative, backslash-led or any `scheme:` value: not the pack's own origin.
fn off_origin(v: &str) -> bool {
    let s = squash(v);
    let s = s.replace('\\', "/");
    if s.starts_with("//") {
        return true;
    }
    match s.find(':') {
        Some(n) if n > 0 => s[..n].bytes().enumerate().all(|(i, b)| {
            b.is_ascii_alphabetic() || (i > 0 && (b.is_ascii_digit() || b"+-.".contains(&b)))
        }),
        _ => false,
    }
}

/// Every (tag, attribute, value) in `<...>` tags; values quoted, unquoted or absent.
fn attrs(t: &str) -> Vec<(String, String, String)> {
    let b = t.as_bytes();
    let stop = |c: u8| WS.contains(&c) || c == b'>' || c == b'/' || c == b'=';
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(o) = t[i..].find('<') {
        i += o + 1;
        let start = i;
        while i < b.len() && !stop(b[i]) {
            i += 1;
        }
        let tag = t[start..i].to_string();
        loop {
            while i < b.len() && (WS.contains(&b[i]) || b[i] == b'/') {
                i += 1;
            }
            if i >= b.len() || b[i] == b'>' || b[i] == b'<' {
                break;
            }
            let n0 = i;
            i += 1; // a lone '=' or '"' is part of a name, as in the HTML tokenizer
            while i < b.len() && !stop(b[i]) {
                i += 1;
            }
            let name = t[n0..i].to_string();
            while i < b.len() && WS.contains(&b[i]) {
                i += 1;
            }
            let mut val = String::new();
            if b.get(i) == Some(&b'=') {
                i += 1;
                while i < b.len() && WS.contains(&b[i]) {
                    i += 1;
                }
                let (v0, end, next) = match b.get(i) {
                    Some(q @ (b'"' | b'\'')) => {
                        let e = t[i + 1..].find(*q as char).map_or(b.len(), |e| i + 1 + e);
                        (i + 1, e, (e + 1).min(b.len()))
                    }
                    _ => {
                        let unq = |c: char| WS.contains(&(c as u8)) && c.is_ascii() || c == '>';
                        let e = t[i..].find(unq).map_or(b.len(), |e| i + e);
                        (i, e, e)
                    }
                };
                val = t[v0..end].to_string();
                i = next;
            }
            out.push((tag.clone(), name, val));
        }
    }
    out
}
