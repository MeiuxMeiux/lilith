//! Incident log (DD-08): append-only, audited, offline-safe ((client, key) applied once).
//! Incidents outlive the season purge (retention keeps them, TESTS-ROLLOUT flow 8). Also
//! the guardian notice outbox every day-of change uses ([`notify_all`]).

use lilith_store::{AuditEvent, Conn, FromRow, Row, Ulid};
use serde::{Deserialize, Serialize};

use crate::menu::{once, Op};
use crate::model::{split, Error, Result, LIVE};
use crate::{run, Runs};

/// The kinds the day-of panel offers (ui/admin/dayof/src/api.js KINDS).
pub const KINDS: [&str; 5] = ["injury", "missing", "behaviour", "allergy", "other"];

#[derive(Debug, Clone, Deserialize)]
pub struct IncidentIn {
    pub kind: String,
    pub note: String,
    pub dependent: Option<String>,
    pub leg: Option<String>,
    /// When it happened (UTC ms); the log time is separate.
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Incident {
    pub id: String,
    pub run: String,
    pub dependent: Option<String>,
    pub leg: Option<String>,
    pub kind: String,
    pub note: String,
    pub at: i64,
    pub by: String,
    pub logged: i64,
}

impl FromRow for Incident {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            run: r.get(1)?,
            dependent: r.get(2)?,
            leg: r.get(3)?,
            kind: r.get(4)?,
            note: r.get(5)?,
            at: r.get(6)?,
            by: r.get(7)?,
            logged: r.get(8)?,
        })
    }
}

/// One notice per distinct guardian with a live seat on `runs` (outbox, DD-15).
pub(crate) fn notify_all(
    t: &Conn<'_>,
    scope: &str,
    runs: &[String],
    kind: &str,
    detail: &str,
    now: i64,
) -> lilith_store::Result<Vec<String>> {
    let mut gs = Vec::<String>::new();
    let q =
        format!("SELECT DISTINCT guardian FROM runs_seats WHERE run_id = ?1 AND state IN {LIVE}");
    for r in runs {
        for (g,) in t.all::<(String,)>(&q, [r])? {
            if !gs.contains(&g) {
                gs.push(g);
            }
        }
    }
    gs.sort();
    for g in &gs {
        t.execute(
            "INSERT INTO runs_notices (run_id, guardian, kind, detail, at_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            (scope, g, kind, detail, now),
        )?;
    }
    Ok(gs)
}

impl Runs {
    /// Log an incident. `Ok(None)` = a replayed key (already logged).
    pub fn log_incident(
        &self,
        run_id: &str,
        by: &str,
        i: &IncidentIn,
        op: &Op,
    ) -> Result<Option<String>> {
        let note = i.note.trim();
        if !KINDS.contains(&i.kind.as_str()) || note.is_empty() || note.len() > 2000 {
            return Err(Error::Invalid("kind, note 1-2000".into()));
        }
        let now = self.now();
        let id = Ulid::new().to_string();
        self.db.write_audited(|t| {
            if let Err(e) = run::get(t, run_id) {
                return split::<Option<String>>(Err(e)).map(|r| (r, None));
            }
            match once(t, op, run_id, "incident", now) {
                Ok(true) => {}
                Ok(false) => return Ok((Ok(None), None)),
                Err(e) => return split::<Option<String>>(Err(e)).map(|r| (r, None)),
            }
            t.execute(
                "INSERT INTO runs_incidents (id, run_id, dependent, leg, kind, note, at_ms, by_user, logged_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                (&id, run_id, &i.dependent, &i.leg, &i.kind, note, i.at, by, now),
            )?;
            let data = serde_json::json!({ "incident": id, "kind": i.kind, "dependent": i.dependent });
            let ev = AuditEvent {
                actor: by.into(),
                action: "runs.incident".into(),
                target: format!("runs_item:{run_id}"),
                data: data.to_string(),
            };
            Ok((Ok(Some(id.clone())), Some(ev)))
        })?
    }

    /// The run's incidents, oldest first.
    pub fn incidents(&self, run_id: &str) -> Result<Vec<Incident>> {
        Ok(self.db.read(|t| {
            t.all::<Incident>(
                "SELECT id, run_id, dependent, leg, kind, note, at_ms, by_user, logged_ms
                 FROM runs_incidents WHERE run_id = ?1 ORDER BY at_ms, logged_ms",
                [run_id],
            )
        })?)
    }
}
