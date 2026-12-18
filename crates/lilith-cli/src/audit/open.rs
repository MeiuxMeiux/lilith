//! Locate the product database and open it READ-ONLY (`mode=ro` URI: SQLite refuses every
//! write on this connection and never creates the file).

use crate::contract::{Exit, Fail};
use crate::doctor::product_config;
use lilith_kernel::config::DataDir;
use lilith_store::Store;
use std::path::{Path, PathBuf};

/// `<data>/db/lilith.sqlite`, or the data dir of `./lilith.toml` without `--data`.
pub fn database(data: Option<&Path>) -> Result<PathBuf, Fail> {
    let db = match data {
        Some(d) => DataDir::new(d).database(),
        None => {
            let cfg = Path::new("lilith.toml");
            product_config(cfg)
                .map_err(|e| Fail::new(Exit::Usage, format!("{}: {e}", cfg.display())))?
                .ok_or_else(|| {
                    Fail::new(Exit::Usage, "lilith.toml not found")
                        .instruct("run inside a product repo, or pass --data <dir>")
                })?
                .data
                .database()
        }
    };
    let db = std::path::absolute(&db).unwrap_or(db);
    if !db.is_file() {
        return Err(
            Fail::new(Exit::Usage, format!("no database at {}", db.display()))
                .instruct("pass --data <product data dir> (the one holding db/lilith.sqlite)"),
        );
    }
    Ok(db)
}

/// A store whose connections are opened with `mode=ro`.
pub fn read_only(db: &Path) -> Result<Store, Fail> {
    Store::open(uri(db)).map_err(|e| Fail::new(Exit::Internal, format!("{}: {e}", db.display())))
}

/// `file:<abs path>?mode=ro`, with the URI metacharacters in the path percent-encoded.
pub fn uri(db: &Path) -> String {
    let mut s = String::from("file:");
    for c in db.to_string_lossy().chars() {
        match c {
            '%' => s.push_str("%25"),
            '?' => s.push_str("%3f"),
            '#' => s.push_str("%23"),
            c => s.push(c),
        }
    }
    s.push_str("?mode=ro");
    s
}
