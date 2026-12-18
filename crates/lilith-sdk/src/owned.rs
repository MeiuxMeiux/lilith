//! Table ownership for plugin migrations: every table, index, trigger and view a
//! migration names must start with the plugin's prefix (`<id>_`, `-` becoming `_`).
//!
//! Checked names: after `TABLE`/`INDEX`/`TRIGGER`/`VIEW` (past `IF NOT EXISTS`), after
//! the first `ON` of a `CREATE INDEX`/`CREATE TRIGGER`, and after `INTO`, `UPDATE`,
//! `FROM`, `JOIN` and `REFERENCES` (not `ON UPDATE`, `UPDATE OF`, `DO UPDATE SET`). Quoted names count; schema-qualified names
//! (`main.x`) and `sqlite_*` are refused. Strict on purpose: a migration may not read,
//! write or reference another owner's tables (table-valued functions are refused too).
//! Additive-only is the K1-03 linter's job (`lilith_store::migrate::lint`).
//! At runtime this is only the friendly error: names after a FROM-list comma slip past
//! it, and the SQLite authorizer (`lilith_store::authorizer`) is the wall (W1-16).

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Word(String),
    Quoted(String),
    Punct(u8),
}

impl Tok {
    fn is(&self, kw: &str) -> bool {
        matches!(self, Tok::Word(w) if w.eq_ignore_ascii_case(kw))
    }
    fn name(&self) -> Option<&str> {
        match self {
            Tok::Word(w) | Tok::Quoted(w) => Some(w),
            Tok::Punct(_) => None,
        }
    }
}

/// `Ok(())` if every object `sql` names starts with `prefix` (case-insensitive).
pub fn check(sql: &str, prefix: &str) -> Result<(), String> {
    let t = tokens(sql);
    let mut on_pending = false;
    for (i, tok) in t.iter().enumerate() {
        let next = |k: usize| t.get(i + k);
        let at = if tok.is("TABLE") || tok.is("INDEX") || tok.is("TRIGGER") || tok.is("VIEW") {
            if tok.is("INDEX") || tok.is("TRIGGER") {
                on_pending = true;
            }
            let skip = next(1).is_some_and(|n| n.is("IF")) as usize * 3;
            Some(i + 1 + skip)
        } else if tok.is("ON") && on_pending {
            on_pending = false;
            Some(i + 1)
        } else if tok.is("UPDATE") {
            let after_on = i > 0 && t[i - 1].is("ON");
            let skip = if next(1).is_some_and(|n| n.is("OR")) {
                2
            } else {
                0
            };
            let trig = next(1).is_some_and(|n| n.is("ON") || n.is("OF") || n.is("SET"));
            (!after_on && !trig).then_some(i + 1 + skip)
        } else if ["INTO", "FROM", "JOIN", "REFERENCES"]
            .iter()
            .any(|k| tok.is(k))
        {
            next(1).is_some_and(|n| n.name().is_some()).then_some(i + 1)
        } else {
            None
        };
        if let Some(j) = at {
            owned_at(&t, j, prefix)?;
        }
    }
    Ok(())
}

fn owned_at(t: &[Tok], j: usize, prefix: &str) -> Result<(), String> {
    let name = t.get(j).and_then(Tok::name).ok_or("missing object name")?;
    if t.get(j + 1) == Some(&Tok::Punct(b'.')) {
        return Err(format!("schema-qualified name {name}.* is not allowed"));
    }
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("sqlite_") || !lower.starts_with(&prefix.to_ascii_lowercase()) {
        return Err(format!("{name} is not an own table (prefix {prefix})"));
    }
    Ok(())
}

/// Words, quoted identifiers and `.`/`(` punctuation; string literals and comments
/// are skipped.
fn tokens(sql: &str) -> Vec<Tok> {
    let b = sql.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let c = b[i];
        match c {
            b'\'' => {
                i += 1;
                while i < b.len() && b[i] != b'\'' {
                    i += 1;
                }
                i += 1;
            }
            b'"' | b'`' | b'[' => {
                let close = if c == b'[' { b']' } else { c };
                let s = i + 1;
                i = s;
                while i < b.len() && b[i] != close {
                    i += 1;
                }
                out.push(Tok::Quoted(sql[s..i.min(b.len())].to_string()));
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
            b'.' | b'(' | b')' | b',' | b';' => {
                out.push(Tok::Punct(c));
                i += 1;
            }
            _ if c.is_ascii_alphanumeric() || c == b'_' => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                out.push(Tok::Word(sql[s..i].to_string()));
            }
            _ => i += 1,
        }
    }
    out
}

#[cfg(test)]
#[path = "owned_bypass_tests.rs"]
mod bypass_tests;
