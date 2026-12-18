//! A2P claim reconciliation (SMS-A2P-RECON). A claim whose provider outcome is unknown
//! (no `executed` event, older than [`STUCK_AFTER_MS`]) blocks its step; the operator
//! states the outcome, no provider is called here. Everything is insert-only (0006):
//! - [`A2p::release`]: the provider did not act; the step may be claimed once more (the
//!   next claim generation, `sms_a2p_reclaims`).
//! - [`A2p::confirm`]: the provider did act; an `executed` event with the stated resource
//!   id is appended, so the step is never submitted again.

use lilith_store::{AuditEvent, Conn};

use super::A2p;
use crate::a2p_error::{A2pError, A2pResult};
use crate::a2p_plan::A2pStep;
use crate::error::sql_int;

/// A claim younger than this may still be in flight: it is not listed and cannot be resolved.
pub const STUCK_AFTER_MS: u64 = 15 * 60 * 1000;

/// One stuck claim: its step, generation (0 = the first claim), plan and claim time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stuck {
    pub step: A2pStep,
    pub gen: u32,
    pub plan_hash: String,
    pub at_ms: u64,
}

const CLAIMS: &str = "(SELECT step, 0 AS gen, plan_hash, at_ms FROM sms_a2p_claims
     UNION ALL SELECT step, gen, plan_hash, at_ms FROM sms_a2p_reclaims)";

fn stuck_sql(one: bool) -> String {
    let and = if one {
        "AND c.step = ?2 AND c.gen = ?3"
    } else {
        ""
    };
    format!(
        "SELECT c.step, c.gen, c.plan_hash, c.at_ms FROM {CLAIMS} c
         WHERE c.at_ms <= ?1 {and}
           AND NOT EXISTS (SELECT 1 FROM sms_a2p_resolutions r
                           WHERE r.step = c.step AND r.gen = c.gen)
           AND NOT EXISTS (SELECT 1 FROM sms_a2p_events e
                           WHERE e.plan_hash = c.plan_hash AND e.event = 'executed')
         ORDER BY c.at_ms"
    )
}

type Row = (String, i64, String, i64);

fn to_stuck((step, gen, plan_hash, at): Row) -> Option<Stuck> {
    Some(Stuck {
        step: A2pStep::parse(&step)?,
        gen: u32::try_from(gen).ok()?,
        plan_hash,
        at_ms: u64::try_from(at).ok()?,
    })
}

/// Claim `step` for `hash` at the current generation (one per release so far). Inside
/// the caller's write transaction; `false` = already claimed (in flight or unreconciled).
pub(crate) fn claim(
    t: &Conn<'_>,
    step: &str,
    hash: &str,
    at: i64,
    by: &str,
) -> lilith_store::Result<bool> {
    let q = "SELECT COUNT(*) FROM sms_a2p_resolutions WHERE step = ?1 AND outcome = 'released'";
    let (gen,): (i64,) = t.one(q, [step])?;
    let n = if gen == 0 {
        t.execute(
            "INSERT INTO sms_a2p_claims (step, plan_hash, at_ms, by_who)
             VALUES (?1, ?2, ?3, ?4) ON CONFLICT (step) DO NOTHING",
            (step, hash, at, by),
        )?
    } else {
        t.execute(
            "INSERT INTO sms_a2p_reclaims (step, gen, plan_hash, at_ms, by_who)
             VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (step, gen) DO NOTHING",
            (step, gen, hash, at, by),
        )?
    };
    Ok(n == 1)
}

impl A2p {
    fn cutoff(&self) -> A2pResult<i64> {
        Ok(sql_int((self.clock)().saturating_sub(STUCK_AFTER_MS))?)
    }

    /// Every stuck claim, oldest first.
    pub fn stuck(&self) -> A2pResult<Vec<Stuck>> {
        let cut = self.cutoff()?;
        let rows: Vec<Row> = self.store.read(|t| t.all(&stuck_sql(false), [cut]))?;
        Ok(rows.into_iter().filter_map(to_stuck).collect())
    }

    /// The provider did not act on claim `gen` of `step`: one more claim is allowed (audited).
    pub fn release(&self, step: A2pStep, gen: u32, by: &str) -> A2pResult<()> {
        self.resolve(step, gen, None, by)
    }

    /// The provider did act on claim `gen` of `step`, creating `resource`: recorded as
    /// executed (audited); the step stays claimed.
    pub fn confirm(&self, step: A2pStep, gen: u32, resource: &str, by: &str) -> A2pResult<()> {
        let ok =
            (1..=128).contains(&resource.len()) && resource.bytes().all(|b| b.is_ascii_graphic());
        if !ok {
            return Err(A2pError::Invalid("resource id".into()));
        }
        self.resolve(step, gen, Some(resource), by)
    }

    fn resolve(&self, step: A2pStep, gen: u32, res: Option<&str>, by: &str) -> A2pResult<()> {
        let (cut, now) = (self.cutoff()?, sql_int((self.clock)())?);
        let st = step.as_str();
        let outcome = res.map_or("released", |_| "confirmed");
        let done = self.store.write_audited(|t| {
            let rows: Vec<Row> = t.all(&stuck_sql(true), (cut, st, i64::from(gen)))?;
            let Some((_, _, hash, _)) = rows.into_iter().next() else {
                return Ok((false, None));
            };
            t.execute(
                "INSERT INTO sms_a2p_resolutions (step, gen, outcome, at_ms, by_who)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                (st, gen, outcome, now, by),
            )?;
            if let Some(res) = res {
                t.execute(
                    "INSERT INTO sms_a2p_events (step, event, plan_hash, body, once_micros,
                         month_micros, resource_id, at_ms, by_who)
                     SELECT step, 'executed', plan_hash, body, once_micros, month_micros,
                         ?2, ?3, ?4
                     FROM sms_a2p_events WHERE plan_hash = ?1 AND event = 'created' LIMIT 1",
                    (hash.as_str(), res, now, by),
                )?;
            }
            let audit = AuditEvent {
                actor: by.into(),
                action: format!("sms.a2p_{outcome}"),
                target: format!("sms:a2p:{st}"),
                data: format!("claim gen {gen} plan {}", &hash[..12]),
            };
            Ok((true, Some(audit)))
        })?;
        done.then_some(()).ok_or(A2pError::NotStuck)
    }
}
