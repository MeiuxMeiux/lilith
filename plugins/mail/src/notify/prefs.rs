//! Per-user switches. No row means the role default; a set writes one row per
//! (user, kind, channel) and never deletes. A locking kind ([`Kind::locks_when_affected`])
//! cannot be switched off while the host says one of the user's bookings is affected,
//! and is always wanted in that state, whatever an older row says.

use lilith_sdk::caps::{CapError, Ctx};

use super::{Kind, Role, CHANNEL_MAIL, KINDS};

/// One kind's effective switch for a user (what the settings page shows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pref {
    pub kind: Kind,
    pub on: bool,
    /// Send time in minutes after local midnight, for timed kinds.
    pub at_min: Option<i64>,
    /// Switched on and not changeable right now (an affected booking).
    pub locked: bool,
}

/// Why [`set`] refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The kind is locked on while a booking of this user is affected.
    Locked,
    /// `at_min` outside 0..1440.
    BadTime,
}

fn row<H>(
    ctx: &Ctx<'_, H>,
    user: &str,
    kind: Kind,
) -> Result<Option<(i64, Option<i64>)>, CapError> {
    let rows: Vec<(i64, Option<i64>)> = ctx.all(
        "SELECT enabled, at_min FROM mail_notify_prefs
         WHERE user_id = ?1 AND kind = ?2 AND channel = ?3",
        &[&user, &kind.as_str(), &CHANNEL_MAIL],
    )?;
    Ok(rows.into_iter().next())
}

/// The effective switch for one kind.
pub fn get<H>(
    ctx: &Ctx<'_, H>,
    (user, role): (&str, Role),
    kind: Kind,
    affected: bool,
) -> Result<Pref, CapError> {
    let r = row(ctx, user, kind)?;
    let locked = affected && kind.locks_when_affected();
    let on = locked || r.map_or(role.default_on(kind), |r| r.0 == 1);
    let at_min = r.and_then(|r| r.1).or(role.default_at(kind));
    Ok(Pref {
        kind,
        on,
        at_min,
        locked,
    })
}

/// True when `user` should get `kind` by mail now.
pub fn wants<H>(
    ctx: &Ctx<'_, H>,
    who: (&str, Role),
    kind: Kind,
    affected: bool,
) -> Result<bool, CapError> {
    Ok(get(ctx, who, kind, affected)?.on)
}

/// Every kind, effective, in display order.
pub fn list<H>(ctx: &Ctx<'_, H>, who: (&str, Role), affected: bool) -> Result<Vec<Pref>, CapError> {
    KINDS
        .into_iter()
        .map(|k| get(ctx, who, k, affected))
        .collect()
}

/// Switch `kind` on or off (and optionally move its time) for `user`.
pub fn set<H>(
    ctx: &Ctx<'_, H>,
    (user, role): (&str, Role),
    kind: Kind,
    (on, at_min): (bool, Option<i64>),
    affected: bool,
    now_ms: i64,
) -> Result<Result<Pref, Refused>, CapError> {
    if !on && affected && kind.locks_when_affected() {
        return Ok(Err(Refused::Locked));
    }
    if at_min.is_some_and(|m| !(0..1440).contains(&m)) {
        return Ok(Err(Refused::BadTime));
    }
    ctx.execute(
        "INSERT INTO mail_notify_prefs (user_id, kind, channel, enabled, at_min, updated_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (user_id, kind, channel) DO UPDATE SET enabled = excluded.enabled,
            at_min = COALESCE(excluded.at_min, at_min), updated_ms = excluded.updated_ms",
        &[
            &user,
            &kind.as_str(),
            &CHANNEL_MAIL,
            &i64::from(on),
            &at_min,
            &now_ms,
        ],
    )?;
    Ok(Ok(get(ctx, (user, role), kind, affected)?))
}
