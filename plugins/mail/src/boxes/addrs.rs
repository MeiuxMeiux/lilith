//! Addresses admin: list (with forwards and new-thread counts), create, edit, add a
//! forward target. Addresses are never deleted (an edit can switch one off: `active`).
//! Forward targets start unverified; nothing is sent to one until it verifies, and in
//! test mode only an allowlisted target can ([`crate::send::verify`]).

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use super::view::{parse, scoped};
use crate::admin::{mask, Reply};
use crate::send::{from, testmode, verify};

/// Longest display name and signature.
pub const NAME_MAX: usize = 80;
pub const SIGNATURE_MAX: usize = 2000;
const MODES: [&str; 3] = ["inbox", "forward", "both"];

/// A local part: 1..=64 of `a-z 0-9 . _ -`, not starting or ending with a dot.
pub fn local_ok(l: &str) -> bool {
    (1..=64).contains(&l.len())
        && !l.starts_with('.')
        && !l.ends_with('.')
        && l.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn text_ok(t: &str, max: usize, lines: bool) -> bool {
    t.chars().count() <= max && t.chars().all(|c| !c.is_control() || (lines && c == '\n'))
}

/// Every active address the caller may read, with its forwards (targets masked unless `full`).
pub fn list<H>(ctx: &Ctx<'_, H>, read: Option<&[i64]>, full: bool) -> Result<Reply, CapError> {
    let rows: Vec<(i64, String)> = ctx.all(
        "SELECT a.id, json_object('id', a.id, 'local_part', a.local_part,
            'display_name', a.display_name, 'mode', a.mode, 'signature', a.signature,
            'catch_all', a.is_catch_all,
            'unread', (SELECT COUNT(*) FROM mail_threads t
                WHERE t.address_id = a.id AND t.state = 'new'))
         FROM mail_addresses a WHERE a.active = 1 ORDER BY a.local_part",
        &[],
    )?;
    let fw: Vec<(i64, i64, String, Option<i64>)> = ctx.all(
        "SELECT id, address_id, target, verified_ms FROM mail_forwards
         WHERE active = 1 ORDER BY id",
        &[],
    )?;
    let mut items = Vec::new();
    for (id, j) in rows.iter().filter(|r| scoped(read, r.0)) {
        let mut v = parse(j)?;
        v["catch_all"] = (v["catch_all"] == 1).into();
        let f = fw.iter().filter(|f| f.1 == *id).map(|f| {
            let t = if full { f.2.clone() } else { mask(&f.2) };
            json!({ "id": f.0, "target": t, "verified": f.3.is_some() })
        });
        v["forwards"] = f.collect::<Vec<_>>().into();
        items.push(v);
    }
    let domain = from::domain(ctx)?.unwrap_or_default();
    let test_mode = testmode::state(ctx)?.on;
    Ok(Reply::ok(
        json!({ "domain": domain, "test_mode": test_mode, "items": items }),
    ))
}

fn s<'v>(b: &'v Value, k: &str) -> Option<&'v str> {
    b[k].as_str().map(str::trim)
}

/// New address `{local_part, display_name, mode}`; 409 `taken` when the local part exists.
pub fn create<H>(ctx: &Ctx<'_, H>, b: &Value, now_ms: i64) -> Result<Reply, CapError> {
    let local = s(b, "local_part").unwrap_or_default().to_ascii_lowercase();
    let name = s(b, "display_name").unwrap_or_default();
    let mode = s(b, "mode").unwrap_or("inbox");
    if !local_ok(&local) {
        return Ok(Reply::unprocessable("bad_local_part", Value::Null));
    }
    if !text_ok(name, NAME_MAX, false) || !MODES.contains(&mode) {
        return Ok(Reply::unprocessable("bad_input", Value::Null));
    }
    let n = ctx.execute(
        "INSERT INTO mail_addresses (local_part, display_name, mode, created_ms, updated_ms)
         VALUES (?1, ?2, ?3, ?4, ?4) ON CONFLICT (local_part) DO NOTHING",
        &[&local, &name, &mode, &now_ms],
    )?;
    if n == 0 {
        return Ok(Reply::err(409, "taken", Value::Null));
    }
    Ok(Reply::ok(json!({ "id": from::by_local(ctx, &local)? })))
}

/// Edit `{mode?, display_name?, signature?}` of an existing address.
pub fn update<H>(ctx: &Ctx<'_, H>, id: i64, b: &Value, now_ms: i64) -> Result<Reply, CapError> {
    let known: Vec<(i64,)> = ctx.all("SELECT id FROM mail_addresses WHERE id = ?1", &[&id])?;
    if known.is_empty() {
        return Ok(Reply::not_found());
    }
    let (mode, name, sig) = (s(b, "mode"), s(b, "display_name"), b["signature"].as_str());
    let ok = mode.is_none_or(|m| MODES.contains(&m))
        && name.is_none_or(|n| text_ok(n, NAME_MAX, false))
        && sig.is_none_or(|t| text_ok(t, SIGNATURE_MAX, true));
    if !ok {
        return Ok(Reply::unprocessable("bad_input", Value::Null));
    }
    ctx.execute(
        "UPDATE mail_addresses SET mode = COALESCE(?2, mode),
            display_name = COALESCE(?3, display_name), signature = COALESCE(?4, signature),
            updated_ms = ?5 WHERE id = ?1",
        &[&id, &mode, &name, &sig, &now_ms],
    )?;
    Ok(Reply::ok(json!({ "id": id })))
}

/// Add forward target `{target}` (unverified). The verify mail is not sent from here.
pub fn forward<H>(ctx: &Ctx<'_, H>, id: i64, b: &Value, now_ms: i64) -> Result<Reply, CapError> {
    if from::of(ctx, id)?.is_none() {
        return Ok(Reply::not_found());
    }
    match verify::add(ctx, id, s(b, "target").unwrap_or_default(), now_ms)? {
        Ok((fid, _token)) => Ok(Reply::ok(json!({ "id": fid, "verified": false }))),
        Err(_) => Ok(Reply::unprocessable("bad_target", Value::Null)),
    }
}
