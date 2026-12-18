//! reserve / settle / release / ci: each one ledger call, priced from the one table.

use super::{args, budget, db, usd};
use crate::contract::{Exit, Fail};
use lilith_ledger::{Charge, StoreLedger, DEFAULT_TTL_MS};
use lilith_store::Ulid;
use serde_json::{json, Value};

const RESERVE_USAGE: &str =
    "lilith spend reserve <source.item> <qty> --scope s [--ttl secs] [--prices F] [--config F]";
const SETTLE_USAGE: &str = "lilith spend settle <hold> [--actual qty] [--config F]";
const RELEASE_USAGE: &str = "lilith spend release <hold> [--config F]";
const CI_USAGE: &str = "lilith spend ci <minutes> --run <id> [--prices F] [--config F]";
const CI_ITEM: &str = "ci.linux_minute";

pub fn reserve(rest: &[String]) -> Result<Value, Fail> {
    let allowed = ["--config", "--prices", "--scope", "--ttl"];
    let o = args::parse(rest, &allowed, 2, RESERVE_USAGE)?;
    let scope = args::word("--scope", o.scope.clone(), RESERVE_USAGE)?;
    let qty = args::qty("qty", &o.pos[1], RESERVE_USAGE)?;
    let item = o.pos[0].as_str();
    let micros = args::prices(&o)?
        .quote(item, qty)
        .map_err(|e| Fail::new(Exit::Usage, e.to_string()).instruct(RESERVE_USAGE))?;
    let ttl_ms = o.ttl.map_or(DEFAULT_TTL_MS, |s| s.saturating_mul(1000));
    let (store, _) = db::open(o.config.as_deref())?;
    let ledger = StoreLedger::new(store).ttl_ms(ttl_ms);
    let charge = Charge {
        scope: &scope,
        plugin: "cli",
        provider: item,
        units: qty,
        micros,
    };
    let h = ledger.reserve(&charge).map_err(budget)?;
    Ok(json!({
        "hold": h.id.to_string(), "item": item, "qty": qty, "scope": scope,
        "micros": h.micros, "usd": usd(h.micros), "ttl_s": ttl_ms / 1000,
    }))
}

fn hold_id(v: &str, usage: &str) -> Result<Ulid, Fail> {
    v.parse::<Ulid>()
        .map_err(|_| Fail::new(Exit::Usage, format!("bad hold id {v:?}")).instruct(usage))
}

pub fn settle(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(rest, &["--actual", "--config"], 1, SETTLE_USAGE)?;
    let id = hold_id(&o.pos[0], SETTLE_USAGE)?;
    let (store, _) = db::open(o.config.as_deref())?;
    let Some((units, reserved, item, _)) = db::hold(&store, id)? else {
        return Err(budget(lilith_ledger::BudgetError::UnknownReservation(
            id.to_string(),
        )));
    };
    let actual = o.actual.unwrap_or(units);
    if actual > units {
        let f = Fail::new(Exit::Usage, format!("actual {actual} > reserved {units}"));
        return Err(f.instruct("reserve again for the rest; a hold never grows"));
    }
    // Pro rata on the reserved amount, so a price-table change never alters a hold.
    let micros = match units {
        0 => 0,
        u => u64::try_from(u128::from(reserved) * u128::from(actual) / u128::from(u))
            .unwrap_or(reserved),
    };
    StoreLedger::new(store).commit(id, micros).map_err(budget)?;
    Ok(json!({
        "hold": id.to_string(), "item": item, "actual": actual, "reserved_qty": units,
        "micros": micros, "usd": usd(micros), "released_micros": reserved - micros,
    }))
}

pub fn release(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(rest, &["--config"], 1, RELEASE_USAGE)?;
    let id = hold_id(&o.pos[0], RELEASE_USAGE)?;
    let (store, _) = db::open(o.config.as_deref())?;
    StoreLedger::new(store).release(id).map_err(budget)?;
    Ok(json!({"hold": id.to_string(), "released": true}))
}

/// Reserve + commit `minutes` of `ci.linux_minute` in scope `ci`, once per run id. The
/// run is keyed in the entry's `plugin` column; if two calls race, the first inserted
/// row wins and the other releases its own hold.
pub fn ci(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(rest, &["--config", "--prices", "--run"], 1, CI_USAGE)?;
    let run = args::word("--run", o.run.clone(), CI_USAGE)?;
    let minutes = args::qty("minutes", &o.pos[0], CI_USAGE)?;
    let micros = args::prices(&o)?
        .quote(CI_ITEM, minutes)
        .map_err(|e| Fail::new(Exit::Usage, e.to_string()))?;
    let key = format!("ci.run:{run}");
    let (store, _) = db::open(o.config.as_deref())?;
    let dup = |(id, m, _): (Ulid, u64, String)| {
        json!({"run": run, "charged": false, "hold": id.to_string(), "micros": m,
               "usd": usd(m), "note": "run already charged"})
    };
    if let Some(first) = db::first_for(&store, &key)? {
        return Ok(dup(first));
    }
    let ledger = StoreLedger::new(store.clone());
    let charge = Charge {
        scope: "ci",
        plugin: &key,
        provider: CI_ITEM,
        units: minutes,
        micros,
    };
    let h = match ledger.reserve(&charge) {
        Ok(h) => h,
        Err(e) => {
            return db::first_for(&store, &key)?
                .map(dup)
                .ok_or_else(|| budget(e))
        }
    };
    match db::first_for(&store, &key)? {
        Some(first) if first.0 != h.id => {
            ledger.release(h.id).map_err(budget)?;
            Ok(dup(first))
        }
        _ => {
            ledger.commit(h.id, h.micros).map_err(budget)?;
            Ok(
                json!({"run": run, "charged": true, "hold": h.id.to_string(),
                      "minutes": minutes, "micros": h.micros, "usd": usd(h.micros)}),
            )
        }
    }
}
