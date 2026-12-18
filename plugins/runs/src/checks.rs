//! Check-in / check-out per dependent per leg (DD-08). A plain check is an offline-safe
//! write ((client, key) applied once). The last leg is the handover: leaving it needs
//! [`Runs::checkout`] to a listed pickup person whose code the household verifies (it logs
//! every try and rate-limits misses); a refusal is audited here too. The code is never
//! stored.

use lilith_store::{AuditEvent, Conn};
use serde::Deserialize;

use crate::legs::legs_in;
use crate::manifest::{Miss, Roster};
use crate::menu::{once, Op};
use crate::model::{split, Error, Result};
use crate::{run, Runs};

fn ev(by: &str, action: &str, run: &str, data: serde_json::Value) -> Option<AuditEvent> {
    Some(AuditEvent {
        actor: by.into(),
        action: action.into(),
        target: format!("runs_item:{run}"),
        data: data.to_string(),
    })
}

/// The dependent holds a confirmed seat and `leg` is one of the run's legs; returns
/// whether `leg` is the last (handover) leg.
fn guard(t: &Conn<'_>, run_id: &str, dep: &str, leg: &str) -> Result<bool> {
    let r = run::get(t, run_id)?;
    let (n,): (i64,) = t.one(
        "SELECT COUNT(*) FROM runs_seats WHERE run_id = ?1 AND dependent = ?2 AND state = 'confirmed'",
        (run_id, dep),
    )?;
    if n == 0 {
        return Err(Error::State);
    }
    let legs = legs_in(t, &r)?;
    match legs.iter().position(|l| l.id == leg) {
        Some(i) => Ok(i + 1 == legs.len()),
        None => Err(Error::Unknown),
    }
}

fn put(
    t: &Conn<'_>,
    run: &str,
    dep: &str,
    leg: &str,
    dir: &str,
    pickup: Option<&str>,
    (by, now): (&str, i64),
) -> lilith_store::Result<usize> {
    t.execute(
        "INSERT INTO runs_checkins (run_id, dependent, leg, dir, pickup_id, by_user, at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        (run, dep, leg, dir, pickup, by, now),
    )
}

/// A check-out: the listed pickup person and the code they give (never stored).
#[derive(Debug, Clone, Deserialize)]
pub struct Handover {
    pub dependent: String,
    pub leg: String,
    pub pickup: String,
    pub code: String,
}

impl Runs {
    /// Check a dependent in or out of a leg. `Ok(false)` = a replayed key.
    pub fn check(
        &self,
        run: &str,
        dep: &str,
        leg: &str,
        dir: &str,
        by: &str,
        op: &Op,
    ) -> Result<bool> {
        if dir != "in" && dir != "out" {
            return Err(Error::Invalid("dir is in or out".into()));
        }
        let now = self.now();
        self.db.write(|t| {
            let last = match guard(t, run, dep, leg) {
                Ok(l) => l,
                Err(e) => return split(Err(e)),
            };
            if last && dir == "out" {
                return split(Err(Error::Invalid(
                    "checkout needs a pickup person and code".into(),
                )));
            }
            match once(t, op, run, "check", now) {
                Ok(true) => {}
                Ok(false) => return Ok(Ok(false)),
                Err(e) => return split(Err(e)),
            }
            put(t, run, dep, leg, dir, None, (by, now))?;
            Ok(Ok(true))
        })?
    }

    /// Hand a dependent to a listed pickup person, who must give their code.
    /// `Ok(Err(miss))` = refused (audited, nothing checked out).
    pub fn checkout(
        &self,
        run: &str,
        h: &Handover,
        by: &str,
        roster: &dyn Roster,
    ) -> Result<std::result::Result<(), Miss>> {
        let (dep, leg, pickup) = (h.dependent.as_str(), h.leg.as_str(), h.pickup.as_str());
        self.db.read(|t| split(guard(t, run, dep, leg)))??;
        let got = roster.verify(by, dep, &h.code);
        let res = match got {
            Ok(id) if id == pickup => Ok(()),
            Ok(_) => Err(Miss::Wrong),
            Err(m) => Err(m),
        };
        let now = self.now();
        Ok(self.db.write_audited(|t| {
            let data = serde_json::json!({ "dependent": dep, "leg": leg, "pickup": pickup });
            if let Err(m) = res {
                let why = if m == Miss::Limited { "limited" } else { "code" };
                let d = serde_json::json!({ "dependent": dep, "leg": leg, "pickup": pickup, "why": why });
                return Ok((Err(m), ev(by, "runs.checkout.refused", run, d)));
            }
            put(t, run, dep, leg, "out", Some(pickup), (by, now))?;
            Ok((Ok(()), ev(by, "runs.checkout", run, data)))
        })?)
    }
}
