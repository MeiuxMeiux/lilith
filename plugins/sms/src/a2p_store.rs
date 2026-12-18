//! A2P plan events: insert-only `sms_a2p_events` rows (0004), one per created, approved
//! or executed plan. The newest event for a hash is its state.

use lilith_store::Conn;
use serde_json::Value;

use crate::a2p_error::{A2pError, A2pResult};
use crate::a2p_plan::{A2pStep, DryRun};
use crate::error::sql_int;

/// A plan's lifecycle events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Event {
    Created,
    Approved,
    Executed,
}

impl Event {
    pub fn as_str(self) -> &'static str {
        match self {
            Event::Created => "created",
            Event::Approved => "approved",
            Event::Executed => "executed",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        [Event::Created, Event::Approved, Event::Executed]
            .into_iter()
            .find(|e| e.as_str() == s)
    }
}

/// A stored plan: its step, body as created, furthest event, and the resource id once executed.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    pub step: A2pStep,
    pub hash: String,
    pub body: Value,
    pub state: Event,
    pub resource_id: String,
}

type Row = (String, String, String, String);

fn parse(rows: Vec<Row>) -> A2pResult<Vec<Stored>> {
    let mut out: Vec<Stored> = Vec::new();
    for (step, event, hash, text) in rows {
        let (Some(step), Some(ev)) = (A2pStep::parse(&step), Event::parse(&event)) else {
            continue;
        };
        if let Some(s) = out.iter_mut().find(|s| s.hash == hash) {
            if ev > s.state {
                s.state = ev;
                if ev == Event::Executed {
                    s.resource_id = text;
                }
            }
            continue;
        }
        let body = serde_json::from_str(&text).map_err(|e| A2pError::Invalid(e.to_string()))?;
        let resource_id = String::new();
        out.push(Stored {
            step,
            hash,
            body,
            state: ev,
            resource_id,
        });
    }
    Ok(out)
}

/// Every plan, oldest first. Executed rows carry the resource id in the 4th column.
pub fn all(t: &Conn<'_>) -> A2pResult<Vec<Stored>> {
    let rows: Vec<Row> = t.all(
        "SELECT step, event, plan_hash,
                CASE event WHEN 'executed' THEN resource_id ELSE body END
         FROM sms_a2p_events ORDER BY seq",
        [],
    )?;
    parse(rows)
}

/// The plan with `hash`, if one was created.
pub fn get(t: &Conn<'_>, hash: &str) -> A2pResult<Option<Stored>> {
    Ok(all(t)?.into_iter().find(|s| s.hash == hash))
}

/// Append one event for `run`.
pub(crate) fn record(
    t: &Conn<'_>,
    run: &DryRun,
    ev: Event,
    res: &str,
    at: u64,
    by: &str,
) -> A2pResult<()> {
    let body = run.body.to_string();
    t.execute(
        "INSERT INTO sms_a2p_events (step, event, plan_hash, body, once_micros, month_micros,
             resource_id, at_ms, by_who)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        (
            run.step.as_str(),
            ev.as_str(),
            run.hash.as_str(),
            body.as_str(),
            sql_int(run.cost.once_micros)?,
            sql_int(run.cost.month_micros)?,
            res,
            sql_int(at)?,
            by,
        ),
    )?;
    Ok(())
}
