//! Source parsing for route_perms_lits.rs: comment stripping, call args, `&str` consts.
use std::collections::BTreeMap;

/// Code only: line comments dropped, cut at the first inline `#[cfg(test)] mod x {`.
pub fn code(src: &str) -> String {
    let inline = |(i, a): &(usize, &str)| {
        let rest = src[i + a.len()..].trim_start();
        rest.starts_with("mod ") && rest.lines().next().is_some_and(|l| l.contains('{'))
    };
    let cut = src.match_indices("#[cfg(test)]").find(inline);
    let src = &src[..cut.map_or(src.len(), |(i, _)| i)];
    let lines = src.lines().filter(|l| !l.trim_start().starts_with("//"));
    lines.map(|l| format!("{l}\n")).collect()
}

/// The 3rd top-level argument of the call whose `(` is at `open`.
pub fn third(s: &str, open: usize) -> Option<String> {
    let (mut depth, mut n, mut cur) = (0i32, 0, String::new());
    for ch in s[open + 1..].chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => n += 1,
            _ => {}
        }
        cur.extend((n == 2).then_some(ch));
    }
    let arg = cur.trim_start_matches(',').trim(); // cur starts at the 2nd top-level comma
    (n >= 2).then(|| arg.trim_start_matches('&').to_string())
}

pub fn quoted(s: &str) -> Option<String> {
    let a = s.find('"')? + 1;
    Some(s[a..a + s[a..].find('"')?].to_string())
}

/// `const NAME: &str = "..";` in one file.
pub fn consts(src: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for l in src.lines() {
        let kv = l.split_once("const ").and_then(|x| x.1.split_once('='));
        let Some((head, val)) = kv else { continue };
        let (name, ty) = head.split_once(':').unwrap_or((head, ""));
        if ty.trim() == "&str" && val.trim().starts_with('"') {
            out.insert(name.trim().to_string(), quoted(val).unwrap_or_default());
        }
    }
    out
}
