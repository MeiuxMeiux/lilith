//! Wizard progress: one insert-only `sms_setup_steps` row per applied step. A step with
//! a row is done; resume starts at the first step without one.

use lilith_store::Conn;

use crate::error::sql_int;
use crate::setup_error::SetupResult;
use crate::setup_fake::{Labelled, Resource};
use crate::setup_plan::{Step, StepPlan};

/// An applied step as recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub step: Step,
    pub plan_hash: String,
    pub resource_id: String,
    /// True when the labelled resource already existed (nothing was created).
    pub adopted: bool,
}

type Row = (String, String, String, i64);

/// Every applied step, oldest first (first row per step wins).
pub fn applied(t: &Conn<'_>) -> SetupResult<Vec<Applied>> {
    let rows: Vec<Row> = t.all(
        "SELECT step, plan_hash, resource_id, adopted FROM sms_setup_steps ORDER BY seq",
        [],
    )?;
    let mut out: Vec<Applied> = Vec::new();
    for (step, plan_hash, resource_id, adopted) in rows {
        let Some(step) = Step::parse(&step) else {
            continue;
        };
        if out.iter().any(|a| a.step == step) {
            continue;
        }
        out.push(Applied {
            step,
            plan_hash,
            resource_id,
            adopted: adopted == 1,
        });
    }
    Ok(out)
}

/// The first step without a row, or `None` when setup is complete.
pub fn next(t: &Conn<'_>) -> SetupResult<Option<Step>> {
    let done = applied(t)?;
    Ok(Step::ALL
        .into_iter()
        .find(|s| !done.iter().any(|a| a.step == *s)))
}

/// Append the row for an applied step.
pub(crate) fn record(
    t: &Conn<'_>,
    p: &StepPlan,
    r: &Labelled<Resource>,
    adopted: bool,
    now: u64,
    by: &str,
) -> SetupResult<Applied> {
    t.execute(
        "INSERT INTO sms_setup_steps (step, plan_hash, resource_id, label, adopted,
             once_micros, month_micros, set_ms, set_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        (
            p.step.as_str(),
            p.hash.as_str(),
            r.get().id.as_str(),
            p.label.as_str(),
            i64::from(adopted),
            sql_int(p.cost.once_micros)?,
            sql_int(p.cost.month_micros)?,
            sql_int(now)?,
            by,
        ),
    )?;
    Ok(Applied {
        step: p.step,
        plan_hash: p.hash.clone(),
        resource_id: r.get().id.clone(),
        adopted,
    })
}
