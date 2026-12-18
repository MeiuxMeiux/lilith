//! Own FTS5 virtual tables in the plugin migration wall (lilith review 2026-11-23 F1, F3).
//! F1: the authorizer never sees module arguments, so after a migration every own virtual
//! table's `content=` option is read from `sqlite_master`: empty (contentless) or an own
//! `<prefix>*` table only. F3: FTS5 merges and `rebuild` delete from the index's own shadow
//! tables; [`is_shadow`] lets exactly those (`<own vtab>_data|_idx|_docsize|_content|_config`).

use rusqlite::{params, Connection};

use crate::authorizer::own;

const SHADOW: [&str; 5] = ["_data", "_idx", "_docsize", "_content", "_config"];

/// Own virtual tables already in the schema (lower case).
pub(super) fn own_vtabs(c: &Connection, prefix: &str) -> rusqlite::Result<Vec<(String, String)>> {
    let p = prefix.to_ascii_lowercase();
    let q = "SELECT lower(name), sql FROM sqlite_master WHERE type = 'table'
        AND sql LIKE 'CREATE VIRTUAL TABLE%' AND lower(substr(name, 1, ?2)) = ?1";
    let mut st = c.prepare(q)?;
    let rows = st.query_map(params![p, p.len() as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

/// `table` is a shadow table of one of `vtabs`.
pub(super) fn is_shadow(vtabs: &[String], table: &str) -> bool {
    let t = table.to_ascii_lowercase();
    vtabs.iter().any(|v| {
        t.strip_prefix(v.as_str())
            .is_some_and(|s| SHADOW.contains(&s))
    })
}

/// The refusal for a `content=` naming a foreign table, if any.
pub(super) fn foreign_content(prefix: &str, name: &str, sql: &str) -> Option<String> {
    let v = content_value(sql)?;
    let ok = v.is_empty() || own(prefix, &v, Some("main")).is_ok();
    (!ok).then(|| format!("{name}: content={v} is not an own table"))
}

/// The `content` option's value (unquoted), if the statement has one.
fn content_value(sql: &str) -> Option<String> {
    let low = sql.to_ascii_lowercase();
    let b = low.as_bytes();
    let mut from = 0;
    while let Some(i) = low[from..].find("content").map(|i| i + from) {
        from = i + 7;
        let before = low[..i].trim_end().chars().last();
        let rest = low[from..].trim_start();
        if !matches!(before, Some('(' | ',')) || !rest.starts_with('=') {
            continue;
        }
        let start = b.len() - rest.len() + 1;
        let v = sql[start..].trim_start();
        let close = match v.chars().next() {
            Some(q @ ('\'' | '"' | '`')) => Some(q),
            Some('[') => Some(']'),
            _ => None,
        };
        return Some(match close {
            Some(q) => v[1..].split(q).next().unwrap_or("").to_string(),
            None => v.split([',', ')', ' ']).next().unwrap_or("").to_string(),
        });
    }
    None
}
