//! W1-07 scanner lexing: JS string literals, `${…}` expansion, and URL defs per file
//! (see `ui_parity_scan.rs` for the rules).
#![allow(dead_code)]

use std::collections::BTreeMap;

pub const SAMPLE: &str = "nocturne";

pub fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn is_url(s: &str) -> bool {
    s.starts_with("/admin/api/") || s.starts_with("/p/")
}

/// The identifier `s` ends with ("" when none).
pub fn last_ident(s: &str) -> &str {
    &s[s.trim_end_matches(word).len()..]
}

/// Literal bodies with the offset of each opening quote; `${…}` is kept verbatim.
pub fn literals(line: &str) -> Vec<(usize, String)> {
    let (b, mut i, mut out) = (line.as_bytes(), 0, Vec::new());
    while i < b.len() {
        let q = b[i];
        if matches!(q, b'\'' | b'"' | b'`') {
            let (start, mut depth) = (i + 1, 0);
            i += 1;
            while i < b.len() && !(b[i] == q && depth == 0) {
                if q == b'`' && b[i] == b'$' && b.get(i + 1) == Some(&b'{') {
                    (depth, i) = (depth + 1, i + 1);
                } else if depth > 0 && b[i] == b'}' {
                    depth -= 1;
                }
                i += 1;
            }
            out.push((start - 1, line[start..i.min(b.len())].to_string()));
        }
        i += 1;
    }
    out
}

/// Expand `${…}` (defs by name, `URLS.x` by `x`, `f(…)` by `f`) and cut the query.
pub fn expand(raw: &str, defs: &BTreeMap<String, String>) -> String {
    let (mut out, mut rest) = (String::new(), raw);
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        let mut depth = 0;
        let end = rest[at..].find(|c| {
            depth += i32::from(c == '{') - i32::from(c == '}');
            c == '}' && depth == 0
        });
        let end = end.map_or(rest.len(), |e| at + e);
        let expr = rest[at + 2..end].trim();
        let key = expr.split('(').next().unwrap_or("").rsplit('.').next();
        out.push_str(match defs.get(key.unwrap_or("")) {
            Some(v) => v,
            None if expr.contains('?') => "",
            None => SAMPLE,
        });
        rest = rest.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    out.split('?').next().unwrap_or("").to_string()
}

/// The name a literal is bound to: `name: '…'`, `name = '…'`, `name: (a) => `…``.
fn named(before: &str) -> Option<&str> {
    let mut t = before.trim_end();
    if let Some(h) = t.strip_suffix("=>").map(str::trim_end) {
        t = match h.strip_suffix(')') {
            Some(x) => x[..x.rfind('(')?].trim_end(),
            None => h.trim_end_matches(word).trim_end(),
        };
    }
    let eq = || {
        t.strip_suffix('=')
            .filter(|x| !x.ends_with(['=', '!', '<', '>']))
    };
    let n = last_ident(t.strip_suffix(':').or_else(eq)?.trim_end());
    (!n.is_empty()).then_some(n)
}

/// URL defs of one file, expanded against each other.
pub fn defs(lines: &[&str]) -> BTreeMap<String, String> {
    let (mut raw, mut open) = (Vec::new(), None::<String>);
    for line in lines {
        let lits = literals(line);
        let found: Vec<_> = lits
            .iter()
            .filter_map(|(q, l)| Some((named(&line[..*q])?, l)))
            .collect();
        let t = line.trim();
        if !found.is_empty() {
            raw.extend(found.into_iter().map(|(n, l)| (n.to_string(), l.clone())));
            open = None;
        } else if t.ends_with('{') && t.contains(" = ") {
            let head = t.trim_start_matches("export ").trim_start_matches("const ");
            open = Some(head.chars().take_while(|c| word(*c)).collect());
        } else if t.starts_with('}') {
            open = None;
        } else if let (Some(n), true, Some((_, l))) =
            (&open, t.starts_with("return "), lits.first())
        {
            raw.push((n.clone(), l.clone()));
            open = None;
        }
    }
    let mut out = BTreeMap::new();
    for _ in 0..3 {
        for (n, l) in &raw {
            let v = expand(l, &out);
            if is_url(&v) {
                out.insert(n.clone(), v);
            }
        }
    }
    out
}
