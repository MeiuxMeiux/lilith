//! Dumb scanner for W1-07: admin UI client calls as `(METHOD, path)` pairs.
//!
//! Per file: (1) URL defs `NAME = '…'`, `key: (a) => `…``, or the first `return` literal
//! of a `= … {` def; (2) `${DEF}` expands to the def, a ternary to "", any other `${…}`
//! to [`SAMPLE`]; the query is cut; (3) a call site is a line with a helper (`.get(`,
//! `.post(`, `.put(`, `.del(`, `post(`, `request(`, `getJson(`); its URLs are its
//! literals plus def refs (`X.def`, `CAPS`, `def(`), and `wrap(REF, id)` appends the
//! sample id. Method: the nearest `method:` (this line, the next 3 for an open call, the
//! previous 3 for an `init)` arg), else the helper. An uncalled def that is never a
//! `${prefix}` is checked as GET.
#![allow(dead_code)]

#[path = "ui_parity_lex.rs"]
mod lex;

use std::collections::BTreeSet;
use std::path::PathBuf;

pub use lex::SAMPLE;
use lex::{defs, expand, is_url, last_ident, literals, word};

const HELPERS: [(&str, &str); 7] = [
    (".get(", "GET"),
    (".post(", "POST"),
    (".put(", "PUT"),
    (".del(", "DELETE"),
    ("request(", "GET"),
    ("getJson(", "GET"),
    ("post(", "POST"),
];
const NOT_WRAPPERS: [&str; 7] = ["get", "post", "put", "del", "request", "getJson", "all"];

fn method_in(line: &str) -> Option<String> {
    let at = line.find("method:")?;
    literals(&line[at..]).into_iter().next().map(|(_, l)| l)
}

/// Does `line` reference def `n`? `Some(true)` when the ref is the first of several args
/// to a non-helper wrapper (`one(URLS.packs, id)`).
fn reference(line: &str, n: &str) -> Option<bool> {
    let caps = n.chars().all(|c| c.is_ascii_uppercase() || c == '_');
    line.match_indices(n).find_map(|(at, _)| {
        let (pre, post) = (&line[..at], &line[at + n.len()..]);
        let (p, q) = (
            pre.chars().last().unwrap_or(' '),
            post.chars().next().unwrap_or(' '),
        );
        if word(p) || word(q) || !(p == '.' || caps || q == '(') || pre.ends_with("${") {
            return None;
        }
        let head = pre
            .trim_end_matches(|c| word(c) || c == '.')
            .strip_suffix('(');
        let wrapper = head.is_some_and(|h| !NOT_WRAPPERS.contains(&last_ident(h)));
        Some(wrapper && post.starts_with(", "))
    })
}

/// Every `(METHOD, path)` the files' client code calls (see the module doc).
pub fn scan(files: &[PathBuf]) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for f in files {
        let text = std::fs::read_to_string(f).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let defs = defs(&lines);
        let mut called = BTreeSet::new();
        for (i, line) in lines.iter().enumerate() {
            let Some((_, verb)) = HELPERS.iter().find(|(h, _)| line.contains(h)) else {
                continue;
            };
            let near =
                |r: std::ops::Range<usize>| r.filter_map(|j| method_in(lines.get(j)?)).next();
            let ahead = || near(i + 1..i + 4).filter(|_| line.trim_end().ends_with('{'));
            let behind = || near(i.saturating_sub(3)..i).filter(|_| line.contains("init)"));
            let m = method_in(line)
                .or_else(ahead)
                .or_else(behind)
                .unwrap_or(verb.to_string());
            let lits = literals(line).into_iter().map(|(_, l)| expand(&l, &defs));
            let mut urls: Vec<String> = lits.filter(|u| is_url(u)).collect();
            for (n, v) in &defs {
                if let Some(wrapped) = reference(line, n) {
                    called.insert(n.clone());
                    urls.push(if wrapped {
                        format!("{v}/{SAMPLE}")
                    } else {
                        v.clone()
                    });
                }
            }
            out.extend(urls.into_iter().map(|u| (m.clone(), u)));
        }
        for (n, v) in &defs {
            if !called.contains(n) && !text.contains(&format!("${{{n}}}")) {
                out.insert(("GET".into(), v.clone()));
            }
        }
    }
    out
}
