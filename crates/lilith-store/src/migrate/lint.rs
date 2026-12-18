//! Load-time migration linter: migrations are additive only (AGENTS.md no-wipe rule).
//!
//! Refused, case-insensitive, outside quotes and comments: `DROP` of anything (so also
//! `ALTER ... DROP`), `TRUNCATE`, `DELETE FROM` without a `WHERE` in the same statement,
//! `ALTER ... RENAME`, and the connection-level verbs `ATTACH`, `DETACH`, `VACUUM`, `PRAGMA`.

const BANNED: &[&str] = &["TRUNCATE", "ATTACH", "DETACH", "VACUUM", "PRAGMA"];

/// `Ok(())` if the migration SQL is additive; otherwise the reason it is refused.
pub fn check(sql: &str) -> Result<(), String> {
    for stmt in statements(sql) {
        let has = |w: &str| stmt.iter().any(|s| s.eq_ignore_ascii_case(w));
        if has("DROP") {
            return Err(if has("ALTER") {
                "ALTER ... DROP is not additive".into()
            } else {
                "DROP is not additive".into()
            });
        }
        if let Some(b) = BANNED.iter().find(|b| has(b)) {
            return Err(format!("{b} is not allowed in a migration"));
        }
        if has("ALTER") && has("RENAME") {
            return Err("ALTER ... RENAME is not additive".into());
        }
        if unscoped_delete(&stmt) {
            return Err("DELETE without WHERE is not additive".into());
        }
    }
    Ok(())
}

/// A `DELETE FROM` with no `WHERE` after it (`ON DELETE CASCADE` is not a delete).
fn unscoped_delete(stmt: &[String]) -> bool {
    let at = stmt
        .windows(2)
        .position(|w| w[0].eq_ignore_ascii_case("DELETE") && w[1].eq_ignore_ascii_case("FROM"));
    match at {
        Some(i) => !stmt[i..].iter().any(|w| w.eq_ignore_ascii_case("WHERE")),
        None => false,
    }
}

/// Bare words per `;`-separated statement, skipping quoted text, bracketed names and
/// comments (a comment also separates words, so `DROP/**/TABLE` is two words).
fn statements(sql: &str) -> Vec<Vec<String>> {
    let b = sql.as_bytes();
    let (mut out, mut cur, mut i) = (Vec::new(), Vec::new(), 0);
    while i < b.len() {
        let c = b[i];
        match c {
            b'\'' | b'"' | b'`' | b'[' => {
                let close = if c == b'[' { b']' } else { c };
                i += 1;
                while i < b.len() && b[i] != close {
                    i += 1;
                }
                i += 1;
            }
            b'-' if b.get(i + 1) == Some(&b'-') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i += 2;
            }
            b';' => {
                out.push(std::mem::take(&mut cur));
                i += 1;
            }
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                cur.push(sql[s..i].to_string());
            }
            _ => i += 1,
        }
    }
    out.push(cur);
    out
}
