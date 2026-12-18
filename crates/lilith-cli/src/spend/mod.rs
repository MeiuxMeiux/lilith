//! `lilith spend *` and `lilith art quote` (card W5-06): the paid-things budget over
//! lilith-ledger, priced from the one table (`lilith_ledger::prices`). Paid things default
//! to a $0 cap; no command here raises or sets a cap, and nothing generates art.

mod args;
mod db;
mod run;
pub mod spec;

use crate::contract::cmds::take_json;
use crate::contract::{emit, Exit, Fail};
use lilith_ledger::{BudgetError, Clock, StoreLedger, SystemClock};
use serde_json::{json, Value};
use std::process::ExitCode;

/// `cmd` is `spend` or `art`; `args` are the words after it.
pub fn main(cmd: &str, args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let verb = rest.first().map(String::as_str).unwrap_or("");
    let tail = rest.get(1..).unwrap_or_default();
    let (id, r) = match (cmd, verb) {
        ("art", "quote") => ("art-quote", art_quote(tail)),
        ("spend", "status") => ("spend-status", status(tail)),
        ("spend", "reserve") => ("spend-reserve", run::reserve(tail)),
        ("spend", "settle") => ("spend-settle", run::settle(tail)),
        ("spend", "release") => ("spend-release", run::release(tail)),
        ("spend", "ci") => ("spend-ci", run::ci(tail)),
        _ => {
            let f = Fail::new(Exit::Usage, format!("unknown {cmd} verb {verb:?}"))
                .instruct("lilith help --json");
            ("help", Err(f))
        }
    };
    emit(id, json, r, |d| println!("{}", text(d)))
}

/// Human output: one `key: value` line per top-level field.
fn text(d: &Value) -> String {
    match d.as_object() {
        Some(m) => m
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join("\n"),
        None => d.to_string(),
    }
}

const ART_USAGE: &str = "lilith art quote <n> [--size 512|1024|2048] [--prices F] [--json]";

/// Prices only: opens no database, makes no network call, writes nothing.
fn art_quote(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(rest, &["--prices", "--size"], 1, ART_USAGE)?;
    let n = args::qty("n", &o.pos[0], ART_USAGE)?;
    let size = o.size.unwrap_or(1024);
    let item = format!("art.image_{size}");
    let prices = args::prices(&o)?;
    let unit = prices
        .unit(&item)
        .map_err(|_| Fail::new(Exit::Usage, format!("no art size {size}")).instruct(ART_USAGE))?;
    let micros = prices
        .quote(&item, n)
        .map_err(|e| Fail::new(Exit::Usage, e.to_string()))?;
    Ok(json!({
        "item": item, "n": n, "size": size, "unit_micros": unit, "micros": micros,
        "usd": usd(micros), "reserved": false, "generated": false,
    }))
}

const STATUS_USAGE: &str = "lilith spend status [--scope s] [--config F] [--json]";

fn status(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(rest, &["--config", "--scope"], 0, STATUS_USAGE)?;
    let (store, path) = db::open(o.config.as_deref())?;
    let ledger = StoreLedger::new(store.clone());
    let scopes = match o.scope {
        Some(s) => vec![args::word("--scope", Some(s), STATUS_USAGE)?],
        None => db::scopes(&store)?,
    };
    let now = SystemClock.now_ms();
    let rows = scopes
        .iter()
        .map(|s| db::status(&store, &ledger, s, now))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"db": path.display().to_string(), "scopes": rows}))
}

/// Micro-dollars as a fixed `D.DDDDDD` string (no floats anywhere).
pub(crate) fn usd(micros: u64) -> String {
    format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000)
}

/// Ledger refusals to contract exit classes.
pub(crate) fn budget(e: BudgetError) -> Fail {
    let exit = match &e {
        BudgetError::CapReached { .. } => Exit::Budget,
        BudgetError::UnknownReservation(_)
        | BudgetError::OverReservation { .. }
        | BudgetError::Invalid(_) => Exit::Usage,
        BudgetError::AlreadySettled(_) => Exit::Conflict,
        BudgetError::Store(_) => Exit::Internal,
        _ => Exit::Guard,
    };
    let f = Fail::new(exit, e.to_string());
    match exit {
        Exit::Budget => {
            f.instruct("nothing was charged; only the owner raises a cap (passkey step-up)")
        }
        _ => f,
    }
}
