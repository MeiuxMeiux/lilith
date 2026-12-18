//! Test mode: while on, every outbound message (reply, forward, system) whose recipient is
//! not on the allowlist is parked `held` by the drain and never handed to egress.
//!
//! State lives in `mail_settings` (`test_mode` = on|off, `test_allow` = JSON list). No row
//! means off; a product that wants it on from the first boot calls [`seed`] (writes only
//! when absent, so a later owner decision is never overwritten). Only a caller holding
//! [`PERM`] (no default role: the owner's `*`) may change it; every change appends a
//! `mail_settings_log` row (actor, key, time; never the values).

use lilith_sdk::caps::{CapError, Ctx};

/// Settings key: `on` | `off`.
pub const MODE: &str = "test_mode";
/// Settings key: JSON array of lowercased addresses that may receive mail in test mode.
pub const ALLOW: &str = "test_allow";
/// Permission that changes test mode (owner only).
pub const PERM: &str = "mail.settings";
/// `last_error` on a row test mode held.
pub const HELD: &str = "test mode: recipient not on the allowlist";

/// The live test-mode state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub on: bool,
    pub allow: Vec<String>,
}

impl State {
    /// True when `to` may not receive mail right now.
    pub fn holds(&self, to: &str) -> bool {
        self.on && !self.allows(to)
    }
    /// True when `to` is on the allowlist (case-insensitive, bare address).
    pub fn allows(&self, to: &str) -> bool {
        let to = to.trim().to_ascii_lowercase();
        self.allow.contains(&to)
    }
}

/// Why [`set`] refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The caller does not hold [`PERM`].
    NotOwner,
    /// An allowlist entry is not a plain address.
    BadAddress(String),
}

fn get<H>(ctx: &Ctx<'_, H>, key: &str) -> Result<Option<String>, CapError> {
    let rows: Vec<(String,)> =
        ctx.all("SELECT value FROM mail_settings WHERE key = ?1", &[&key])?;
    Ok(rows.into_iter().next().map(|r| r.0))
}

fn put<H>(ctx: &Ctx<'_, H>, key: &str, value: &str, now_ms: i64) -> Result<(), CapError> {
    ctx.execute(
        "INSERT INTO mail_settings (key, value, updated_ms) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_ms = excluded.updated_ms",
        &[&key, &value, &now_ms],
    )?;
    Ok(())
}

fn log<H>(ctx: &Ctx<'_, H>, actor: &str, key: &str, now_ms: i64) -> Result<(), CapError> {
    ctx.execute(
        "INSERT INTO mail_settings_log (actor, key, created_ms) VALUES (?1, ?2, ?3)",
        &[&actor, &key, &now_ms],
    )?;
    Ok(())
}

/// Read the state live (no cache).
pub fn state<H>(ctx: &Ctx<'_, H>) -> Result<State, CapError> {
    let on = get(ctx, MODE)?.is_some_and(|v| v == "on");
    let allow = get(ctx, ALLOW)?
        .and_then(|j| serde_json::from_str::<Vec<String>>(&j).ok())
        .unwrap_or_default();
    Ok(State { on, allow })
}

/// A plain single address: one `@`, both sides non-empty, no space or control char.
pub fn plain(a: &str) -> bool {
    a.split_once('@')
        .is_some_and(|(l, d)| !l.is_empty() && d.contains('.') && !d.contains('@'))
        && !a
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "<>,;\"".contains(c))
}

fn normalize(allow: &[String]) -> Result<Vec<String>, Refused> {
    let mut out: Vec<String> = Vec::new();
    for a in allow {
        let a = a.trim().to_ascii_lowercase();
        if !plain(&a) {
            return Err(Refused::BadAddress(a));
        }
        if !out.contains(&a) {
            out.push(a);
        }
    }
    Ok(out)
}

/// Owner change: `on` and/or `allow` (None leaves a key as it is). `owner` is the host's
/// live RBAC answer for [`PERM`]. Each key written gets one log row.
pub fn set<H>(
    ctx: &Ctx<'_, H>,
    (actor, owner): (&str, bool),
    on: Option<bool>,
    allow: Option<&[String]>,
    now_ms: i64,
) -> Result<Result<State, Refused>, CapError> {
    if !owner {
        return Ok(Err(Refused::NotOwner));
    }
    let allow = match allow.map(normalize).transpose() {
        Ok(a) => a,
        Err(r) => return Ok(Err(r)),
    };
    if let Some(on) = on {
        put(ctx, MODE, if on { "on" } else { "off" }, now_ms)?;
        log(ctx, actor, MODE, now_ms)?;
    }
    if let Some(a) = allow {
        put(ctx, ALLOW, &serde_json::json!(a).to_string(), now_ms)?;
        log(ctx, actor, ALLOW, now_ms)?;
    }
    Ok(Ok(state(ctx)?))
}

/// First-boot default: test mode on with `allow`, only where no value exists yet.
pub fn seed<H>(ctx: &Ctx<'_, H>, allow: &[String], now_ms: i64) -> Result<(), CapError> {
    let allow = normalize(allow).map_err(|r| CapError::Backend(format!("{r:?}")))?;
    let json = serde_json::json!(allow).to_string();
    for (k, v) in [(MODE, "on"), (ALLOW, json.as_str())] {
        let n = ctx.execute(
            "INSERT INTO mail_settings (key, value, updated_ms) VALUES (?1, ?2, ?3)
             ON CONFLICT (key) DO NOTHING",
            &[&k, &v, &now_ms],
        )?;
        if n == 1 {
            log(ctx, "seed", k, now_ms)?;
        }
    }
    Ok(())
}
