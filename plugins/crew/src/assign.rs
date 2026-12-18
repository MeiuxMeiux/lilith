//! Crew per run: assign (refused when a cert ends on or before the run day), unassign
//! (capacity drops; seats over the new cap are counted and flagged, never cancelled), and
//! the crew cap the runs plugin reads.

use lilith_store::Conn;
use serde::Serialize;

use crate::config;
use crate::model::{unfit, Error, Member, Result, Seat};
use crate::ports::RunRef;
use crate::ratio::{self, Rule};
use crate::roster::{members, Roster};

/// After an unassignment: the crew left and the booked seats over the new cap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Left {
    pub crew: Vec<Seat>,
    pub cap: i64,
    pub overbooked: i64,
}

pub(crate) fn seats(t: &Conn<'_>, run: &str) -> lilith_store::Result<Vec<Seat>> {
    let rows: Vec<(String, String)> = t.all(
        "SELECT member, role FROM crew_assign WHERE run = ?1 ORDER BY at_ms, member",
        (run,),
    )?;
    Ok(rows
        .into_iter()
        .map(|(member, role)| Seat { member, role })
        .collect())
}

/// Fit adults and juniors on `r`'s crew (certs re-read now: one may have lapsed since).
pub(crate) fn fit(
    t: &Conn<'_>,
    r: &RunRef,
    required: &[String],
) -> lilith_store::Result<(i64, i64)> {
    let on: Vec<String> = seats(t, &r.id)?.into_iter().map(|s| s.member).collect();
    let all: Vec<Member> = members(t)?;
    let ok = all
        .iter()
        .filter(|m| on.contains(&m.id) && unfit(m, &r.day, required).is_none());
    let (mut a, mut j) = (0, 0);
    for m in ok {
        if m.tier == "adult" {
            a += 1
        } else {
            j += 1
        }
    }
    Ok((a, j))
}

pub(crate) fn cap_on(t: &Conn<'_>, r: &RunRef) -> lilith_store::Result<(Rule, i64)> {
    let c = config::load(t)?;
    let (a, j) = fit(t, r, &c.required)?;
    Ok((c.rule, ratio::cap(c.rule, a, j, r.seats)))
}

impl Roster {
    fn run_ref(&self, run: &str) -> Result<RunRef> {
        self.runs.run(run).ok_or(Error::Unknown)
    }

    /// The crew on `run`.
    pub fn crew(&self, run: &str) -> Result<Vec<Seat>> {
        Ok(self.store.read(|t| seats(t, run))?)
    }

    /// The seats `run`'s crew allows (None for an unknown run: no crew limit applied
    /// there, the runs plugin still refuses unknown runs itself).
    pub fn cap(&self, run: &str) -> Option<i64> {
        let r = self.runs.run(run)?;
        Some(self.store.read(|t| cap_on(t, &r)).map_or(0, |(_, n)| n))
    }

    /// [`Self::cap`] read on a host connection `t` (unwalled): for a host asking from
    /// inside another plugin's walled transaction, where a nested wall is refused.
    pub fn cap_in(&self, t: &Conn<'_>, run: &str) -> Option<i64> {
        let r = self.runs.run(run)?;
        Some(cap_on(t, &r).map_or(0, |(_, n)| n))
    }

    /// Put `member` on `run` as `role` (a configured role). Re-assigning changes the role.
    pub fn assign(&self, run: &str, member: &str, role: &str) -> Result<Vec<Seat>> {
        let r = self.run_ref(run)?;
        let now = (self.clock)();
        self.store.write(|t| {
            let c = config::load(t)?;
            if !c.roles.iter().any(|x| x == role) {
                return Ok(Err(Error::Invalid("role".into())));
            }
            let Some(m) = members(t)?.into_iter().find(|m| m.id == member) else {
                return Ok(Err(Error::Unknown));
            };
            if let Some(why) = unfit(&m, &r.day, &c.required) {
                return Ok(Err(Error::NotAssignable(why)));
            }
            t.execute(
                "INSERT INTO crew_assign (run, member, role, at_ms) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (run, member) DO UPDATE SET role = excluded.role",
                (run, member, role, now),
            )?;
            t.execute(
                "INSERT INTO crew_assign_log (run, member, role, action, at_ms) VALUES (?1, ?2, ?3, 'assign', ?4)",
                (run, member, role, now),
            )?;
            Ok(Ok(seats(t, run)?))
        })?
    }

    /// Take `member` off `run`. Never cancels a seat: the booked seats over the new cap
    /// come back as `overbooked` for staff to resolve.
    pub fn unassign(&self, run: &str, member: &str) -> Result<Left> {
        let r = self.run_ref(run)?;
        let now = (self.clock)();
        self.store.write(|t| {
            let gone: Vec<(String,)> =
                t.all("SELECT role FROM crew_assign WHERE run = ?1 AND member = ?2", (run, member))?;
            let Some((role,)) = gone.into_iter().next() else {
                return Ok(Err(Error::Unknown));
            };
            t.execute("DELETE FROM crew_assign WHERE run = ?1 AND member = ?2", (run, member))?;
            t.execute(
                "INSERT INTO crew_assign_log (run, member, role, action, at_ms) VALUES (?1, ?2, ?3, 'unassign', ?4)",
                (run, member, &role, now),
            )?;
            let (_, cap) = cap_on(t, &r)?;
            Ok(Ok(Left { crew: seats(t, run)?, cap, overbooked: ratio::over(r.booked, cap) }))
        })?
    }
}
