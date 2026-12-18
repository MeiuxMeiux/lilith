//! A pure parser over `git log` text; no git shell-out anywhere in this crate. The CLI
//! feeds the output of
//! `git log --format='commit %H%nRefs: %D%nDate: %ct%n%n%w(0,4,4)%B'` (newest first).
//! Each record: `commit <hash>`, optional `Refs:` (tags read from `tag: <name>`),
//! optional `Date:` (unix seconds), a blank line, then the message (indented 4 spaces
//! as git prints it; unindented lines are accepted too).

/// Largest log text read (bytes) and most commits kept.
pub const MAX_LOG: usize = 4 * 1024 * 1024;
pub const MAX_COMMITS: usize = 10_000;

/// One commit from the log.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Commit {
    pub hash: String,
    pub tags: Vec<String>,
    /// Unix seconds (0 when the record has no `Date:` line).
    pub date: i64,
    pub subject: String,
    pub body: String,
}

/// Why a log was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LogError {
    #[error("log text is larger than {MAX_LOG} bytes")]
    TooLarge,
    #[error("more than {MAX_COMMITS} commits")]
    TooMany,
    #[error("line {0}: expected `commit <hash>`")]
    Malformed(usize),
}

fn valid_hash(h: &str) -> bool {
    (7..=64).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Control characters other than tab are dropped from every field.
pub(crate) fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| *c == '\t' || !c.is_control())
        .collect()
}

fn tags(refs: &str) -> Vec<String> {
    refs.split(',')
        .filter_map(|r| r.trim().strip_prefix("tag: "))
        .map(|t| clean(t.trim()))
        .filter(|t| !t.is_empty())
        .collect()
}

/// Parse the whole log. Text before the first `commit` line must be blank.
pub fn parse(text: &str) -> Result<Vec<Commit>, LogError> {
    if text.len() > MAX_LOG {
        return Err(LogError::TooLarge);
    }
    let mut out: Vec<Commit> = Vec::new();
    let mut msg: Vec<&str> = Vec::new();
    let mut in_head = false;
    for (n, line) in text.lines().enumerate() {
        if let Some(h) = line.strip_prefix("commit ").map(str::trim) {
            if valid_hash(h) {
                finish(out.last_mut(), &msg);
                msg.clear();
                if out.len() == MAX_COMMITS {
                    return Err(LogError::TooMany);
                }
                out.push(Commit {
                    hash: h.to_ascii_lowercase(),
                    ..Commit::default()
                });
                in_head = true;
                continue;
            }
        }
        let Some(c) = out.last_mut() else {
            if line.trim().is_empty() {
                continue;
            }
            return Err(LogError::Malformed(n + 1));
        };
        if in_head {
            if let Some(r) = line.strip_prefix("Refs:") {
                c.tags = tags(r);
            } else if let Some(d) = line.strip_prefix("Date:") {
                c.date = d.trim().parse().unwrap_or(0);
            } else if line.trim().is_empty() {
                in_head = false;
            } else {
                in_head = false;
                msg.push(line);
            }
            continue;
        }
        msg.push(line);
    }
    finish(out.last_mut(), &msg);
    Ok(out)
}

fn finish(c: Option<&mut Commit>, msg: &[&str]) {
    let Some(c) = c else { return };
    let lines: Vec<String> = msg
        .iter()
        .map(|l| clean(l.strip_prefix("    ").unwrap_or(l)))
        .collect();
    let mut it = lines.iter().skip_while(|l| l.trim().is_empty());
    c.subject = it.next().map(|s| s.trim().to_string()).unwrap_or_default();
    c.body = it
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();
}
