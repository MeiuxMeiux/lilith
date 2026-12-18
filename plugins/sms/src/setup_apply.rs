//! One step's effect: adopt the resource already carrying our label, or reserve (paid
//! steps), create it and settle the hold. Number and webhooks are then attached to the
//! labelled service. Idempotent: a re-run after a crash adopts instead of duplicating.

use crate::setup::{Setup, SETUP_SCOPE};
use crate::setup_error::{SetupError, SetupResult};
use crate::setup_fake::{Labelled, Resource};
use crate::setup_plan::{Step, StepPlan};

/// The step's labelled resource and whether it was adopted (true) or created.
pub(crate) fn ensure(s: &Setup, sp: &StepPlan) -> SetupResult<(Labelled<Resource>, bool)> {
    let (res, adopted) = match s.adoptable(sp.step)?.into_iter().next() {
        Some(r) => (r, true),
        None => (create(s, sp)?, false),
    };
    if matches!(sp.step, Step::Number | Step::Webhooks) {
        let service = s
            .adoptable(Step::Service)?
            .into_iter()
            .next()
            .ok_or(SetupError::Invalid(
                "no labelled service to attach to".into(),
            ))?;
        s.provider.attach(&service, &res).map_err(provider)?;
    }
    Ok((res, adopted))
}

/// Create under the plan's label; a paid step holds `due_now` on the ledger first.
fn create(s: &Setup, sp: &StepPlan) -> SetupResult<Labelled<Resource>> {
    let due = sp.cost.due_now();
    let hold = if sp.cost.is_paid() {
        let h = s
            .budget
            .reserve(SETUP_SCOPE, due)
            .map_err(SetupError::Budget)?;
        Some(h)
    } else {
        None
    };
    let made = s
        .provider
        .create(sp.step, &sp.label)
        .map_err(provider)
        .and_then(|r| {
            Labelled::matching(r, &sp.label).ok_or(SetupError::Provider(
                "created resource lacks our label".into(),
            ))
        });
    if let Some(h) = &hold {
        match &made {
            Ok(_) => s.budget.commit(h, due),
            Err(_) => s.budget.release(h),
        }
    }
    made
}

pub(crate) fn provider(e: crate::ProviderError) -> SetupError {
    match e {
        crate::ProviderError::AccountMismatch => SetupError::AccountMismatch,
        other => SetupError::Provider(other.to_string()),
    }
}
