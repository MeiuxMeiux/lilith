//! Read-only database probes for `doctor selftest` and `doctor bundle`. The file is opened
//! as a `mode=ro` URI, so SQLite itself refuses every write and never creates the file;
//! only names, counts and versions come out, never row data.

use lilith_store::{guard, Store};
use std::path::Path;

/// Open `path` read-only. A missing file is an error (never created).
pub fn open_ro(path: &Path) -> Result<Store, String> {
    if !path.is_file() {
        return Err(format!("{} does not exist", path.display()));
    }
    let abs = std::path::absolute(path).map_err(|e| e.to_string())?;
    let url = url::Url::from_file_path(&abs).map_err(|_| "path is not absolute".to_string())?;
    let uri = format!("{url}?mode=ro");
    Store::open(uri).map_err(|e| format!("read-only open failed: {e}"))
}

/// `PRAGMA quick_check` result ("ok" when healthy).
pub fn quick_check(s: &Store) -> Result<String, String> {
    s.pragma("quick_check").map_err(|e| e.to_string())
}

/// `plugin@version` per applied plugin (highest version), sorted; `None` = no table.
pub fn migrations(s: &Store) -> Result<Option<Vec<String>>, String> {
    s.read(|c| {
        let q = "SELECT name FROM sqlite_master WHERE type = 'table' AND name = '_migrations'";
        if c.opt::<(String,)>(q, [])?.is_none() {
            return Ok(None);
        }
        let q = "SELECT plugin, MAX(version) FROM _migrations GROUP BY plugin ORDER BY plugin";
        let rows: Vec<(String, i64)> = c.all(q, [])?;
        Ok(Some(
            rows.into_iter().map(|(p, v)| format!("{p}@{v}")).collect(),
        ))
    })
    .map_err(|e| e.to_string())
}

/// Table names with row counts (no row data). Names that are not plain identifiers are
/// listed with a count of -1 rather than spliced into SQL.
pub fn tables(s: &Store) -> Result<Vec<(String, i64)>, String> {
    s.read(|c| {
        let q = "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name";
        let names: Vec<(String,)> = c.all(q, [])?;
        let mut out = Vec::new();
        for (n,) in names {
            let count = match guard::ident(&n) {
                Ok(id) => {
                    c.one::<(i64,)>(&format!("SELECT COUNT(*) FROM \"{id}\""), [])?
                        .0
                }
                Err(_) => -1,
            };
            out.push((n, count));
        }
        Ok(out)
    })
    .map_err(|e| e.to_string())
}
