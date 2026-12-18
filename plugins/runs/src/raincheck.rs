//! "Rain-check this trip" (addendum §6): one call cancels the run, turns every live seat
//! into `rain_checked`, grants each paid seat a credit (or records a full refund for the
//! guardians who asked for one), writes one notice per guardian offering the next open
//! runs, and expires the waitlist. A preview writes nothing; a repeat changes nothing and
//! reports the same totals.

use lilith_store::{AuditEvent, Conn};
use serde::{Deserialize, Serialize};

use crate::model::{split, Error, Result, Seat, LIVE, SEAT_COLS};
use crate::{credit, run, tx, Runs};

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RainAsk {
    #[serde(default)]
    pub preview: bool,
    #[serde(default)]
    pub notify: bool,
    /// Guardians who asked for a refund instead of credit.
    #[serde(default)]
    pub refund: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Next {
    pub id: String,
    pub title: String,
    pub starts: i64,
    pub tz: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RainOut {
    pub seats: i64,
    pub guardians: i64,
    pub credit_cents: i64,
    pub refund_cents: i64,
    pub notified: i64,
    pub next: Vec<Next>,
}

fn next(t: &Conn<'_>, run: &str, now: i64) -> lilith_store::Result<Vec<Next>> {
    let q = "SELECT i.id, COALESCE(m.name, i.day), i.starts_ms, i.tz FROM runs_items i
             LEFT JOIN runs_templates m ON m.id = i.template_id WHERE i.id != ?1 AND i.open = 1
             AND i.cancelled = 0 AND i.starts_ms > ?2 ORDER BY i.starts_ms LIMIT 3";
    let rows: Vec<(String, String, i64, String)> = t.all(q, (run, now))?;
    Ok(rows
        .into_iter()
        .map(|(id, title, starts, tz)| Next {
            id,
            title,
            starts,
            tz,
        })
        .collect())
}

fn seats(t: &Conn<'_>, run: &str, states: &str) -> lilith_store::Result<Vec<Seat>> {
    t.all(
        &format!("SELECT {SEAT_COLS} FROM runs_seats WHERE run_id = ?1 AND state IN {states}"),
        [run],
    )
}

/// Totals over the run's rain-checked seats (what a repeat reports).
fn totals(t: &Conn<'_>, run: &str, nx: Vec<Next>) -> lilith_store::Result<RainOut> {
    let q = "SELECT COUNT(*), COUNT(DISTINCT guardian), COALESCE(SUM(refund_cents), 0),
             COALESCE((SELECT SUM(c.cents) FROM runs_credits c JOIN runs_seats s ON s.id = c.seat_id
               WHERE s.run_id = ?1 AND c.key LIKE 'rain:%'), 0)
             FROM runs_seats WHERE run_id = ?1 AND state = 'rain_checked'";
    let (seats, guardians, refund_cents, credit_cents) = t.one(q, [run])?;
    let n = "SELECT COUNT(*) FROM runs_notices WHERE run_id = ?1 AND kind = 'rain_check'";
    let (notified,) = t.one::<(i64,)>(n, [run])?;
    Ok(RainOut {
        seats,
        guardians,
        credit_cents,
        refund_cents,
        notified,
        next: nx,
    })
}

impl Runs {
    pub fn rain_check_trip(&self, run_id: &str, a: &RainAsk, by: &str) -> Result<RainOut> {
        let now = self.now();
        self.db.write_audited(|t| {
            if let Err(e) = run::get(t, run_id) {
                return split(Err(e)).map(|r| (r, None));
            }
            let (live, nx) = (seats(t, run_id, LIVE)?, next(t, run_id, now)?);
            if a.preview {
                let mut g: Vec<&str> = live.iter().map(|s| s.guardian.as_str()).collect();
                g.sort();
                g.dedup();
                let credit = live.iter().filter(|s| !a.refund.contains(&s.guardian)).map(|s| s.paid_cents).sum();
                let refund = live.iter().filter(|s| a.refund.contains(&s.guardian)).map(|s| s.paid_cents).sum();
                let out = RainOut { seats: live.len() as i64, guardians: g.len() as i64,
                    credit_cents: credit, refund_cents: refund, notified: 0, next: nx };
                return Ok((Ok(out), None));
            }
            let c = crate::config::load(t)?;
            let months = crate::policy_rules::rules_for(t, c.policy_version)?.credit_months;
            t.execute("UPDATE runs_items SET cancelled = 1, open = 0 WHERE id = ?1", [run_id])?;
            for s in &live {
                let refund = if a.refund.contains(&s.guardian) { s.paid_cents } else { 0 };
                t.execute(
                    "UPDATE runs_seats SET state = 'rain_checked', hold_until = NULL,
                     refund_cents = ?2, updated_ms = ?3 WHERE id = ?1",
                    (&s.id, refund, now),
                )?;
                let cr = if refund == 0 { s.paid_cents } else { 0 };
                let got = credit::grant(t, s, cr, &format!("rain:{}", s.id), "rain_check", months, by, now)?;
                let note = format!("refund {refund} credit {got}");
                tx::event(t, &s.id, "rain_check", Some(&s.state), "rain_checked", by, &note, now)?;
            }
            t.execute(
                "UPDATE runs_waitlist SET state = 'expired' WHERE run_id = ?1 AND state IN ('waiting','offered')",
                [run_id],
            )?;
            if a.notify {
                let detail = serde_json::json!({ "next": nx }).to_string();
                t.execute(
                    "INSERT INTO runs_notices (run_id, guardian, kind, detail, at_ms)
                     SELECT DISTINCT ?1, s.guardian, 'rain_check', ?2, ?3 FROM runs_seats s
                     WHERE s.run_id = ?1 AND s.state = 'rain_checked' AND NOT EXISTS (SELECT 1
                       FROM runs_notices n WHERE n.run_id = ?1 AND n.guardian = s.guardian
                       AND n.kind = 'rain_check')",
                    (run_id, &detail, now),
                )?;
            }
            let out = totals(t, run_id, nx)?;
            let ev = (!live.is_empty()).then(|| AuditEvent {
                actor: by.into(),
                action: "runs.rain_check".into(),
                target: format!("runs_item:{run_id}"),
                data: serde_json::json!({ "seats": live.len(), "credit_cents": out.credit_cents,
                    "refund_cents": out.refund_cents }).to_string(),
            });
            Ok((Ok::<_, Error>(out), ev))
        })?
    }
}
