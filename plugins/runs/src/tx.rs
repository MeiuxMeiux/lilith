//! The hold transaction. One `BEGIN IMMEDIATE` reads the switch, the run, settles expired
//! holds and offers, counts taken seats (held counts until it expires; live waitlist
//! offers count too), prices and inserts, so concurrent holds can never pass capacity.
//! Capacity = min(run seats or the setting, crew cap): crew may only lower it.

use lilith_store::{Conn, Ulid};

use crate::addons::{self, Pick};
use crate::config::{self, Cfg};
use crate::model::{Error, Result, Seat, SEAT_COLS};
use crate::run::{self, Run};
use crate::{price, waitlist, Crew, Runs};

/// Occupied seats on `run` at `now` (expired holds and offers excluded).
pub(crate) fn taken(t: &Conn<'_>, run: &str, now: i64) -> lilith_store::Result<i64> {
    let (n,) = t.one::<(i64,)>(
        "SELECT (SELECT COUNT(*) FROM runs_seats WHERE run_id = ?1 AND (state IN
           ('pending_checks','confirmed') OR (state = 'held' AND hold_until > ?2)))
         + (SELECT COUNT(*) FROM runs_waitlist WHERE run_id = ?1 AND state = 'offered'
           AND offer_until > ?2)",
        (run, now),
    )?;
    Ok(n)
}

pub(crate) fn capacity(c: &Cfg, crew: &dyn Crew, r: &Run) -> i64 {
    let seats = r.seats.unwrap_or(c.seats);
    crew.cap(&r.id).map_or(seats, |k| seats.min(k)).max(0)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn event(
    t: &Conn<'_>,
    seat: &str,
    action: &str,
    from: Option<&str>,
    to: &str,
    by: &str,
    note: &str,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO runs_events (seat_id, action, from_s, to_s, by_user, note, at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![seat, action, from, to, by, note, now],
    )
    .map(|_| ())
}

pub(crate) fn seat(t: &Conn<'_>, id: &str) -> Result<Seat> {
    let q = format!("SELECT {SEAT_COLS} FROM runs_seats WHERE id = ?1");
    t.opt::<Seat>(&q, [id])?.ok_or(Error::Unknown)
}

/// What a hold asks for.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Ask {
    pub dependent: String,
    #[serde(default)]
    pub addons: Vec<Pick>,
    pub coupon: Option<String>,
}

/// Hold inside the caller's transaction. `reserved` = the caller holds a live waitlist
/// offer for this seat (already counted in `taken`).
pub(crate) fn hold_in(
    t: &Conn<'_>,
    x: &Runs,
    run_id: &str,
    guardian: &str,
    a: &Ask,
    reserved: bool,
) -> Result<Seat> {
    let now = x.now();
    let c = config::load(t)?;
    let r = run::get(t, run_id)?;
    if !c.booking_enabled || !r.open || r.cancelled || r.starts_ms <= now {
        return Err(Error::Closed);
    }
    waitlist::settle(t, x, &r, now)?;
    let live = t.opt::<(String,)>(
        "SELECT id FROM runs_seats WHERE run_id = ?1 AND dependent = ?2
         AND state IN ('held','pending_checks','confirmed')",
        (run_id, &a.dependent),
    )?;
    if live.is_some() {
        return Err(Error::Duplicate);
    }
    let extra = if reserved { 1 } else { 0 };
    if taken(t, run_id, now)? - extra >= capacity(&c, x.crew.as_ref(), &r) {
        return Err(Error::Full);
    }
    let q = price::quote(
        t,
        &c,
        &r,
        (guardian, &a.dependent),
        a.coupon.as_deref(),
        now,
    )?;
    let picks = addons::price(t, run_id, &a.addons)?;
    let add: i64 = picks.iter().map(|p| p.2).sum();
    let id = Ulid::new().to_string();
    let total = q.price_cents - q.discount_cents + add;
    t.execute(
        "INSERT INTO runs_seats (id, run_id, dependent, guardian, state, hold_until, list_cents,
         promo, price_cents, discount_cents, coupon_id, addons_cents, total_cents,
         policy_version, created_ms, updated_ms)
         VALUES (?1, ?2, ?3, ?4, 'held', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
        rusqlite::params![
            &id,
            run_id,
            &a.dependent,
            guardian,
            now + c.hold_ms,
            q.list_cents,
            q.promo,
            q.price_cents,
            q.discount_cents,
            q.coupon_id,
            add,
            total,
            c.policy_version,
            now
        ],
    )?;
    for (addon, zone, cents) in &picks {
        t.execute(
            "INSERT INTO runs_seat_addons (seat_id, addon_id, zone, cents) VALUES (?1, ?2, ?3, ?4)",
            (&id, addon, zone, cents),
        )?;
    }
    event(t, &id, "hold", None, "held", guardian, "", now)?;
    seat(t, &id)
}

impl Runs {
    /// Hold a seat for `a.dependent` (the web layer has checked guardianship).
    pub fn hold(&self, run: &str, guardian: &str, a: &Ask) -> Result<Seat> {
        self.db
            .write(|t| Ok(hold_in(t, self, run, guardian, a, false)))?
    }
}
