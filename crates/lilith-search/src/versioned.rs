//! Versioned FTS tables named `<prefix>_<n>`: the highest complete `n` is live. A
//! rebuild creates and fills `<prefix>_<n+1>` inside one transaction, so the new table
//! appears (and goes live) only when it is full; older tables are kept, never dropped.

use lilith_store::{Conn, Result};

/// `prefix` must be a plain identifier (`[a-z_]`); it is spliced into SQL.
fn checked(prefix: &str) -> &str {
    let ok = !prefix.is_empty() && prefix.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    assert!(ok, "bad fts prefix {prefix:?}");
    prefix
}

/// The table name for version `n`.
pub fn table(prefix: &str, n: i64) -> String {
    format!("{}_{n}", checked(prefix))
}

/// The live version: the highest `n` with a `<prefix>_<n>` table (FTS5 shadow tables
/// such as `<prefix>_1_data` do not parse as versions).
pub fn live(c: &Conn<'_>, prefix: &str) -> Result<Option<i64>> {
    let like = format!("{}\\_%", checked(prefix));
    let names: Vec<(String,)> = c.all(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE ?1 ESCAPE '\\'",
        [&like],
    )?;
    let at = prefix.len() + 1;
    let n = names
        .iter()
        .filter_map(|(name,)| name.get(at..)?.parse::<i64>().ok())
        .max();
    Ok(n)
}
