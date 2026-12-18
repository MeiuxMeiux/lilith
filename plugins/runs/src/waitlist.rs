//! Waitlist with timed offers. [`settle`] runs inside every write on a run: expired holds
//! become `cancelled` (event `expired`), expired offers lapse, and while seats are free the
//! oldest waiting entry gets an offer for `offer_hours` (counted as taken while live).
//! Accepting an offer holds the reserved seat through the normal hold path.

use lilith_store::{Conn, Ulid};

use crate::config;
use crate::model::{Error, Result, Seat};
use crate::run::{self, Run};
use crate::tx::{self, Ask};
use crate::Runs;

pub(crate) fn settle(t: &Conn<'_>, x: &Runs, r: &Run, now: i64) -> Result<()> {
    let gone: Vec<(String,)> = t.all(
        "SELECT id FROM runs_seats WHERE run_id = ?1 AND state = 'held' AND hold_until <= ?2",
        (&r.id, now),
    )?;
    for (id,) in &gone {
        t.execute(
            "UPDATE runs_seats SET state = 'cancelled', updated_ms = ?2 WHERE id = ?1",
            (id, now),
        )?;
        tx::event(
            t,
            id,
            "expired",
            Some("held"),
            "cancelled",
            "system",
            "",
            now,
        )?;
    }
    t.execute(
        "UPDATE runs_waitlist SET state = 'expired' WHERE run_id = ?1 AND state = 'offered'
         AND offer_until <= ?2",
        (&r.id, now),
    )?;
    if r.cancelled || r.starts_ms <= now {
        return Ok(());
    }
    let c = config::load(t)?;
    let cap = tx::capacity(&c, x.crew.as_ref(), r);
    while tx::taken(t, &r.id, now)? < cap {
        let next = t.opt::<(String,)>(
            "SELECT id FROM runs_waitlist WHERE run_id = ?1 AND state = 'waiting'
             ORDER BY created_ms, rowid LIMIT 1",
            [&r.id],
        )?;
        let Some((id,)) = next else { break };
        t.execute(
            "UPDATE runs_waitlist SET state = 'offered', offer_until = ?2 WHERE id = ?1",
            (&id, now + c.offer_ms),
        )?;
    }
    Ok(())
}

impl Runs {
    /// Join the waitlist of a full run (switch on, run open).
    pub fn join_waitlist(&self, run_id: &str, guardian: &str, dependent: &str) -> Result<String> {
        let now = self.now();
        self.db.write(|t| {
            let c = config::load(t)?;
            let r = match run::get(t, run_id) {
                Ok(r) if c.booking_enabled && r.open && !r.cancelled && r.starts_ms > now => r,
                Ok(_) => return Ok(Err(Error::Closed)),
                Err(e) => return Ok(Err(e)),
            };
            settle(t, self, &r, now).map_err(crate::model::store)?;
            if tx::taken(t, run_id, now)? < tx::capacity(&c, self.crew.as_ref(), &r) {
                return Ok(Err(Error::Invalid("seats are free: hold one".into())));
            }
            let dup = t.opt::<(String,)>(
                "SELECT id FROM runs_waitlist WHERE run_id = ?1 AND dependent = ?2
                 AND state IN ('waiting','offered')",
                (run_id, dependent),
            )?;
            if dup.is_some() {
                return Ok(Err(Error::Duplicate));
            }
            let id = Ulid::new().to_string();
            t.execute(
                "INSERT INTO runs_waitlist (id, run_id, dependent, guardian, state, created_ms)
                 VALUES (?1, ?2, ?3, ?4, 'waiting', ?5)",
                (&id, run_id, dependent, guardian, now),
            )?;
            Ok(Ok(id))
        })?
    }

    /// Take a live offer: holds the reserved seat for the entry's dependent.
    pub fn accept_offer(&self, entry: &str, guardian: &str, a: &Ask) -> Result<Seat> {
        let now = self.now();
        self.db.write(|t| {
            type E = (String, String, String, i64);
            let q =
                "SELECT run_id, dependent, guardian, COALESCE(offer_until, 0) FROM runs_waitlist
                     WHERE id = ?1 AND state = 'offered'";
            let Some((run, dep, g, until)) = t.opt::<E>(q, [entry])? else {
                return Ok(Err(Error::Unknown));
            };
            if g != guardian {
                return Ok(Err(Error::NotGuardian));
            }
            if until <= now {
                return Ok(Err(Error::Expired));
            }
            let ask = Ask {
                dependent: dep,
                ..a.clone()
            };
            let s = match tx::hold_in(t, self, &run, guardian, &ask, true) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            t.execute(
                "UPDATE runs_waitlist SET state = 'taken' WHERE id = ?1",
                [entry],
            )?;
            Ok(Ok(s))
        })?
    }

    /// (state, offer_until) of a waitlist entry.
    pub fn waitlist_entry(&self, entry: &str) -> Result<(String, Option<i64>)> {
        let q = "SELECT state, offer_until FROM runs_waitlist WHERE id = ?1";
        self.db.read(|t| t.opt(q, [entry]))?.ok_or(Error::Unknown)
    }

    /// The minute job: settle every run that has not started.
    pub fn tick(&self) -> Result<usize> {
        let now = self.now();
        let runs = self.runs(now, i64::MAX)?;
        for r in &runs {
            self.db
                .write(|t| settle(t, self, r, now).map_err(crate::model::store))?;
        }
        Ok(runs.len())
    }
}
