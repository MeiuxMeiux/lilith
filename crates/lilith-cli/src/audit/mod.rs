//! `lilith audit verify` (card DOGFOOD-12): walk the hash-chained audit log with the
//! kernel verifier on a READ-ONLY connection. Prints rows checked + head hash (exit 0) or
//! the first bad row (exit 6). Never writes, repairs, truncates or rewrites the log.

pub(crate) mod open;

use crate::contract::spec::{Cmd, Flag, JSON};
use crate::contract::{cmds::take_json, emit, Exit, Fail};
use lilith_kernel::audit::{self, Verdict};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::ExitCode;

const DATA: Flag = (
    "--data",
    "path",
    "product data dir (default: data_dir of ./lilith.toml)",
);
const USAGE: &str = "lilith audit verify [--data <dir>] [--json]";

pub const VERIFY: Cmd = Cmd {
    id: "audit-verify",
    path: &["audit", "verify"],
    version: 1,
    summary: "walk the audit hash chain read-only; names the first bad row",
    args: &[],
    flags: &[DATA, JSON],
    exits: &[Exit::Ok, Exit::Usage, Exit::Conflict, Exit::Internal],
};

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = match rest.split_first() {
        Some((v, more)) if v == "verify" => parse(more).and_then(|d| run(d.as_deref())),
        _ => Err(Fail::new(Exit::Usage, format!("unknown audit command {rest:?}")).instruct(USAGE)),
    };
    emit("audit-verify", json, r, text)
}

fn parse(rest: &[String]) -> Result<Option<PathBuf>, Fail> {
    let bad = |m: String| Fail::new(Exit::Usage, m).instruct(USAGE);
    match rest {
        [] => Ok(None),
        [f, dir] if f == "--data" => Ok(Some(dir.into())),
        [f] if f == "--data" => Err(bad("--data needs a value".into())),
        _ => Err(bad(format!("unexpected arguments {rest:?}"))),
    }
}

fn run(data: Option<&std::path::Path>) -> Result<Value, Fail> {
    let db = open::database(data)?;
    let store = open::read_only(&db)?;
    let internal =
        |e: lilith_store::Error| Fail::new(Exit::Internal, format!("{}: {e}", db.display()));
    match audit::verify(&store).map_err(internal)? {
        Verdict::Intact { rows, head } => {
            Ok(json!({"db": db.display().to_string(), "rows": rows, "head": head}))
        }
        Verdict::Broken { seq, reason } => Err(Fail::new(
            Exit::Conflict,
            format!("audit chain broken at row {seq}: {reason}"),
        )
        .instruct("do not repair the log; keep the file and report the row to the owner")
        .with_data(json!({"db": db.display().to_string(), "seq": seq, "reason": reason}))),
    }
}

fn text(d: &Value) {
    if let Some(seq) = d["seq"].as_i64() {
        println!(
            "audit verify: {} first bad row {seq}",
            d["db"].as_str().unwrap_or("")
        );
        return;
    }
    println!(
        "audit verify: {} rows checked, head {}\n  db {}",
        d["rows"],
        d["head"].as_str().unwrap_or(""),
        d["db"].as_str().unwrap_or("")
    );
}
