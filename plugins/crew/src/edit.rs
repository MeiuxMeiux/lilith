//! Edit a member (name, phone, tier), archive and restore. Nothing is deleted: the row
//! before each change goes to `crew_member_log` with who made it. An archived member keeps
//! their certs and run rows but is never assignable or counted (see `model::unfit`), so
//! archiving can lower a run's cap; seats over it are flagged, never cancelled.

use lilith_store::Conn;
use serde::Serialize;

use crate::assign::cap_on;
use crate::model::{Error, Member, Result};
use crate::ratio;
use crate::ready::day_of;
use crate::roster::{check, members, Roster};

/// An upcoming run the member is on, with the cap and the booked seats over it now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trip {
    pub id: String,
    pub title: String,
    pub day: String,
    pub cap: i64,
    pub overbooked: i64,
}

/// After an archive or restore: the member and the upcoming runs they are on (the panel
/// warns when archiving someone still on a future trip).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Archived {
    pub member: Member,
    pub trips: Vec<Trip>,
}

fn one(t: &Conn<'_>, id: &str) -> lilith_store::Result<Option<Member>> {
    Ok(members(t)?.into_iter().find(|m| m.id == id))
}

fn log(t: &Conn<'_>, m: &Member, action: &str, by: &str, now: i64) -> lilith_store::Result<()> {
    let row: Vec<(Option<i64>,)> = t.all(
        "SELECT archived_ms FROM crew_members WHERE id = ?1",
        (&m.id,),
    )?;
    let gone = row.into_iter().next().and_then(|r| r.0);
    t.execute(
        "INSERT INTO crew_member_log (member, action, name, tier, phone, archived_ms, by, at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (&m.id, action, &m.name, &m.tier, &m.phone, gone, by, now),
    )?;
    Ok(())
}

impl Roster {
    /// Change `id`'s name, tier and phone (same rules as adding). `by` is logged.
    pub fn edit_member(
        &self,
        id: &str,
        name: &str,
        tier: &str,
        phone: &str,
        by: &str,
    ) -> Result<Member> {
        let name = check(name, tier, phone)?;
        let now = (self.clock)();
        self.store.write(|t| {
            let Some(m) = one(t, id)? else {
                return Ok(Err(Error::Unknown));
            };
            log(t, &m, "edit", by, now)?;
            t.execute(
                "UPDATE crew_members SET name = ?2, tier = ?3, phone = ?4 WHERE id = ?1",
                (id, name, tier, phone.trim()),
            )?;
            Ok(one(t, id)?.ok_or(Error::Unknown))
        })?
    }

    /// Archive (`on`) or restore `id`. Idempotent; each real change is logged.
    pub fn archive(&self, id: &str, on: bool, by: &str) -> Result<Archived> {
        let now = (self.clock)();
        let today = day_of(now);
        let upcoming = self.runs.upcoming(&today);
        self.store.write(|t| {
            let Some(m) = one(t, id)? else {
                return Ok(Err(Error::Unknown));
            };
            if m.archived != on {
                log(t, &m, if on { "archive" } else { "restore" }, by, now)?;
                t.execute(
                    "UPDATE crew_members SET archived_ms = ?2 WHERE id = ?1",
                    (id, on.then_some(now)),
                )?;
            }
            let on_runs: Vec<(String,)> =
                t.all("SELECT run FROM crew_assign WHERE member = ?1", (id,))?;
            let mut trips = Vec::new();
            for r in upcoming
                .iter()
                .filter(|r| on_runs.iter().any(|x| x.0 == r.id))
            {
                let (_, cap) = cap_on(t, r)?;
                trips.push(Trip {
                    id: r.id.clone(),
                    title: r.title.clone(),
                    day: r.day.clone(),
                    cap,
                    overbooked: ratio::over(r.booked, cap),
                });
            }
            let member = one(t, id)?.ok_or(Error::Unknown);
            Ok(member.map(|member| Archived { member, trips }))
        })?
    }
}
