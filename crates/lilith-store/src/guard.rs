//! SQL guard: the store refuses statements that could wipe data (AGENTS.md no-wipe rule).
//!
//! Refused anywhere in a statement (outside quotes and comments): `DROP`, `TRUNCATE`,
//! `ATTACH`, `DETACH`, `VACUUM`, `PRAGMA` (policy pragmas are set by the pool only).
//! A `DELETE` must carry a `WHERE`. Removing rows people wrote should be [`crate::soft`].

use crate::{Error, Result};

const BANNED: &[&str] = &["DROP", "TRUNCATE", "ATTACH", "DETACH", "VACUUM", "PRAGMA"];

/// Check one SQL statement; `Ok(())` if the store may run it.
pub fn check(sql: &str) -> Result<()> {
    let words = words(sql);
    for w in &words {
        if BANNED.iter().any(|b| w.eq_ignore_ascii_case(b)) {
            return Err(Error::Refused(format!(
                "{} is not allowed",
                w.to_ascii_uppercase()
            )));
        }
    }
    let mut deleting = false;
    for w in &words {
        if w.eq_ignore_ascii_case("DELETE") {
            deleting = true;
        } else if deleting && w.eq_ignore_ascii_case("WHERE") {
            deleting = false;
        }
    }
    if deleting {
        return Err(Error::Refused("DELETE needs a WHERE clause".into()));
    }
    Ok(())
}

/// Validate a bare SQL identifier (table or column): `[a-z_][a-z0-9_]*`, at most 64 bytes.
pub fn ident(name: &str) -> Result<&str> {
    let mut chars = name.chars();
    let ok_first = matches!(chars.next(), Some('a'..='z' | '_'));
    let ok_rest = chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'));
    if ok_first && ok_rest && name.len() <= 64 {
        Ok(name)
    } else {
        Err(Error::BadIdent(name.into()))
    }
}

/// Bare words of a statement, skipping quoted text, bracketed names and comments.
fn words(sql: &str) -> Vec<String> {
    let b = sql.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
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
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                out.push(sql[s..i].to_string());
            }
            _ => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_destructive_words() {
        for sql in [
            "drop index nocturne_idx",
            "VACUUM",
            "attach 'x' as y",
            "pragma foreign_keys=0",
        ] {
            assert!(check(sql).is_err(), "{sql}");
        }
    }

    #[test]
    fn delete_needs_where() {
        assert!(check("DELETE FROM nocturne_posts AS p").is_err());
        assert!(check("DELETE FROM nocturne_posts WHERE id = ?1").is_ok());
    }

    #[test]
    fn quoted_words_and_comments_are_ignored() {
        assert!(check("INSERT INTO posts(title) VALUES ('drop everything')").is_ok());
        assert!(check("SELECT 1 -- vacuum later\n").is_ok());
        assert!(check("SELECT /* pragma */ \"drop\" FROM [truncate]").is_ok());
    }

    #[test]
    fn idents() {
        assert!(ident("nocturne_posts").is_ok());
        for bad in ["", "1x", "posts;--", "Posts", "a b"] {
            assert!(ident(bad).is_err(), "{bad}");
        }
    }
}
