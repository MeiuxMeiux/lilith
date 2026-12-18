//! `lilith export support` (card DS-58): this instance's tickets, roadmap items and
//! changelog entries as one JSON document for an operator dashboard to pull read-only.
//! The database opens as a `mode=ro` URI (SQLite refuses every write, never creates the
//! file) with a 5 s busy timeout; the vault and env files are never read. The row SQL
//! lives in each plugin's `export.rs`, included by path so the CLI never links the web
//! stack (W1-41). Free text is scrubbed: any word holding `@` or an IPv4 becomes
//! `[redacted]`. Shape: docs/EXPORT-SUPPORT.md (`schema: 1`).

#[path = "../../../plugins/changelog/src/export.rs"]
mod changelog;
#[path = "../../../plugins/roadmap/src/export.rs"]
mod roadmap;
mod text;
#[path = "../../../plugins/tickets/src/export.rs"]
mod tickets;

use crate::contract::spec::{Cmd, Flag, JSON};
use crate::contract::{cmds::take_json, emit, Exit, Fail};
use lilith_kernel::config::DataDir;
use lilith_store::{Conn, Store, StoreConfig};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const DATA: Flag = (
    "--data",
    "path",
    "product data dir (default: data_dir of ./lilith.toml)",
);
const SINCE: Flag = (
    "--since",
    "string",
    "only rows changed at/after this UTC date (ISO 8601)",
);
const USAGE: &str = "lilith export support [--data <dir>] [--since <iso>] [--json]";

pub const SUPPORT: Cmd = Cmd {
    id: "export-support",
    path: &["export", "support"],
    version: 1,
    summary: "tickets, roadmap and changelog as JSON, read-only, no personal data",
    args: &[],
    flags: &[DATA, SINCE, JSON],
    exits: &[Exit::Ok, Exit::Usage, Exit::Internal],
};

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = match rest.split_first() {
        Some((v, more)) if v == "support" => parse(more).and_then(|(d, s)| run(d, s)),
        _ => Err(usage(format!("unknown export command {rest:?}"))),
    };
    emit("export-support", json, r, |d| {
        let n = |k: &str| d[k].as_array().map_or(0, Vec::len);
        let (t, r, c) = (n("tickets"), n("roadmap"), n("changelog"));
        println!("export support: {t} tickets, {r} roadmap items, {c} changelog entries");
    })
}

fn usage(m: String) -> Fail {
    Fail::new(Exit::Usage, m).instruct(USAGE)
}

fn parse(rest: &[String]) -> Result<(Option<PathBuf>, i64), Fail> {
    let (mut data, mut since) = (None, 0);
    let mut it = rest.iter();
    while let Some(f) = it.next() {
        let v = it.next().ok_or_else(|| usage(format!("{f} needs a value")));
        match f.as_str() {
            "--data" => data = Some(PathBuf::from(v?)),
            "--since" => {
                since = text::iso_ms(v?)
                    .ok_or_else(|| usage("--since wants YYYY-MM-DD[THH:MM[:SS]][Z]".into()))?
            }
            _ => return Err(usage(format!("unexpected argument {f:?}"))),
        }
    }
    Ok((data, since))
}

fn run(data: Option<PathBuf>, since: i64) -> Result<Value, Fail> {
    let db = match data {
        Some(d) => DataDir::new(&d).database(),
        None => crate::doctor::product_config(Path::new("lilith.toml"))
            .map_err(|e| usage(format!("lilith.toml: {e}")))?
            .ok_or_else(|| usage("lilith.toml not found; pass --data <dir>".into()))?
            .data
            .database(),
    };
    let abs = std::path::absolute(&db).unwrap_or(db);
    if !abs.is_file() {
        return Err(usage(format!("no database at {}", abs.display())));
    }
    let bad = |e: String| Fail::new(Exit::Internal, format!("{}: {e}", abs.display()));
    let url = url::Url::from_file_path(&abs).map_err(|_| bad("path is not absolute".into()))?;
    let cfg = StoreConfig {
        max_connections: 1,
        busy_timeout: Duration::from_secs(5),
    };
    let store = Store::open_with(format!("{url}?mode=ro"), cfg).map_err(|e| bad(e.to_string()))?;
    let mut out = read(&store, since).map_err(|e| bad(e.to_string()))?;
    text::scrub(&mut out);
    Ok(out)
}

type Rows = fn(&Conn<'_>, i64) -> lilith_store::Result<Vec<Value>>;

fn read(store: &Store, since: i64) -> lilith_store::Result<Value> {
    store.read(|c| {
        let mut out = json!({"schema": 1, "since": since});
        let parts: [(&str, &str, Rows); 3] = [
            ("tickets", tickets::TABLE, tickets::rows),
            ("roadmap", roadmap::TABLE, roadmap::rows),
            ("changelog", changelog::TABLE, changelog::rows),
        ];
        for (key, table, rows) in parts {
            let q = "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1";
            let on = c.opt::<(String,)>(q, [table])?.is_some();
            out["plugins"][key] = json!(on);
            out[key] = json!(if on { rows(c, since)? } else { Vec::new() });
        }
        Ok(out)
    })
}
