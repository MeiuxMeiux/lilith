//! Manifest (DD-08): the role-filtered day-of read model. Helper = names + headcount per
//! leg. Supervisor = + paid, unmet checks, allergy flags, pickup persons, contacts and the
//! check state per leg. Medical detail is never here: only the household reason path
//! (audited) shows it. People data comes through the [`Roster`] port (household, DD-02).

use serde::Serialize;
use serde_json::{json, Value};

use crate::legs::legs_in;
use crate::model::{split, Result};
use crate::model::{Seat, SEAT_COLS};
use crate::run::Run;
use crate::{run, Runs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Helper,
    Supervisor,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub relation: String,
    /// Contacts only (empty for pickup persons).
    pub phone: String,
}

/// A dependent as the household knows them (no medical detail).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kid {
    pub name: String,
    pub allergy: Vec<String>,
    pub contacts: Vec<Person>,
    pub pickups: Vec<Person>,
}

/// Why a pickup code was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    Wrong,
    /// Too many misses in the window (429).
    Limited,
}

/// Host port: assignment (DD-10/16 scope a supervisor/helper to their runs) and the
/// household's people and pickup-code check (DD-02; it logs every try).
pub trait Roster: Send + Sync {
    /// The member's day-of role on `run`, if assigned.
    fn role(&self, member: &str, run: &str) -> Option<Role>;
    fn kid(&self, dependent: &str) -> Option<Kid>;
    /// The pickup person id whose code matches, for this dependent.
    fn verify(&self, actor: &str, dependent: &str, code: &str)
        -> std::result::Result<String, Miss>;
}

fn paid(total: i64, paid: i64, refund: i64) -> &'static str {
    match () {
        _ if refund > 0 => "refunded",
        _ if paid >= total => "paid",
        _ if paid > 0 => "partial",
        _ => "unpaid",
    }
}

impl Runs {
    /// Runs on `day` (YYYY-MM-DD) the member is assigned to.
    pub fn day_runs(&self, day: &str, member: &str, roster: &dyn Roster) -> Result<Value> {
        let q = format!(
            "SELECT {} FROM runs_items WHERE day = ?1 AND cancelled = 0 ORDER BY starts_ms",
            run::RUN_COLS
        );
        let rows: Vec<Run> = self.db.read(|t| t.all(&q, [day]))?;
        let mut runs = Vec::new();
        for r in rows
            .into_iter()
            .filter(|r| roster.role(member, &r.id).is_some())
        {
            runs.push(self.run_head(&r)?);
        }
        Ok(json!({ "runs": runs }))
    }

    /// The manifest for `role` (see the module doc for what each role sees).
    pub fn manifest(&self, id: &str, role: Role, roster: &dyn Roster) -> Result<Value> {
        let (r, legs, seats, checks, unmet) = self.db.read(|t| {
            let r = match run::get(t, id) {
                Ok(r) => r,
                Err(e) => return split(Err(e)),
            };
            let q = format!("SELECT {SEAT_COLS} FROM runs_seats WHERE run_id = ?1 AND state = 'confirmed' ORDER BY dependent");
            let seats: Vec<Seat> = t.all(&q, [id])?;
            let checks: Vec<(String, String, String)> = t.all(
                "SELECT c.dependent, c.leg, c.dir FROM runs_checkins c WHERE c.run_id = ?1
                 AND c.id = (SELECT MAX(id) FROM runs_checkins x WHERE x.run_id = c.run_id
                 AND x.dependent = c.dependent AND x.leg = c.leg)",
                [id],
            )?;
            let unmet: Vec<(String, String)> = t.all(
                "SELECT s.id, k.label FROM runs_seats s JOIN runs_checks k ON k.active = 1 AND k.required = 1
                 LEFT JOIN runs_seat_checks c ON c.seat_id = s.id AND c.check_id = k.id
                 WHERE s.run_id = ?1 AND s.state = 'confirmed' AND COALESCE(c.ok, 0) = 0 ORDER BY k.sort",
                [id],
            )?;
            Ok(Ok((r.clone(), legs_in(t, &r)?, seats, checks, unmet)))
        })??;
        let sup = role == Role::Supervisor;
        let kids: Vec<Value> = seats
            .iter()
            .map(|st| {
                let (dep, seat) = (&st.dependent, &st.id);
                let k = roster.kid(dep).unwrap_or_default();
                let name = if k.name.is_empty() { "Child".to_string() } else { k.name };
                if !sup {
                    return json!({ "id": dep, "name": name, "checks": {} });
                }
                let ch: serde_json::Map<String, Value> = checks
                    .iter()
                    .filter(|c| &c.0 == dep)
                    .map(|c| (c.1.clone(), json!(c.2)))
                    .collect();
                let un: Vec<&str> = unmet.iter().filter(|u| &u.0 == seat).map(|u| u.1.as_str()).collect();
                json!({ "id": dep, "name": name, "checks": ch, "paid": paid(st.total_cents, st.paid_cents, st.refund_cents),
                    "unmet": un, "allergy": k.allergy, "pickups": k.pickups, "contacts": k.contacts })
            })
            .collect();
        let run = self.run_head(&r)?;
        Ok(json!({ "run": run, "role": role, "legs": legs, "kids": kids }))
    }

    /// The run as the panel lists it: id, title (its template's name), start, end, zone.
    fn run_head(&self, r: &Run) -> Result<Value> {
        let q = "SELECT name FROM runs_templates WHERE id = ?1";
        let name: Option<(String,)> = self.db.read(|t| t.opt(q, [&r.template]))?;
        let title = name.map_or_else(|| "Run".to_string(), |n| n.0);
        Ok(
            json!({ "id": r.id, "title": title, "starts": r.starts_ms, "ends": r.ends_ms, "tz": r.tz }),
        )
    }
}
