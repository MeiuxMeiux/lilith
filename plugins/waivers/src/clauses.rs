//! Key clauses. A body's clauses are its blank-line paragraphs, numbered `c1, c2, ...` in
//! order (the signing island numbers them the same way); one starting `[initials]` must
//! be initialled on every signature of that version.

use crate::model::{Error, Result};

pub const MAX_INITIALS: usize = 4;

/// The ids of the clauses that need initials.
pub fn keyed(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut para, mut n) = (String::new(), 0usize);
    let mut end = |para: &mut String| {
        let p = para.trim();
        if !p.is_empty() {
            n += 1;
            let rest = p.strip_prefix("[initials]").map(str::trim);
            if rest.is_some_and(|r| !r.is_empty()) {
                out.push(format!("c{n}"));
            }
        }
        para.clear();
    };
    for line in body.lines() {
        if line.trim().is_empty() {
            end(&mut para);
        } else {
            para.push_str(line);
            para.push('\n');
        }
    }
    end(&mut para);
    out
}

/// The given initials checked against `body`: every key clause initialled (1 to 4
/// characters, no control characters), nothing else. Sorted by clause id order.
pub fn check(body: &str, given: &[(String, String)]) -> Result<Vec<(String, String)>> {
    let bad = || Error::Invalid("bad_initials");
    let want = keyed(body);
    if given.len() != want.len() {
        return Err(bad());
    }
    let mut out = Vec::with_capacity(want.len());
    for id in want {
        let v = given
            .iter()
            .find(|(k, _)| *k == id)
            .ok_or_else(bad)?
            .1
            .trim();
        let n = v.chars().count();
        if n == 0 || n > MAX_INITIALS || v.chars().any(char::is_control) {
            return Err(bad());
        }
        out.push((id, v.to_string()));
    }
    Ok(out)
}
