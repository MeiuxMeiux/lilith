//! Recipients, cost estimate and cap facts shared by broadcast dry-run and send.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use super::{Admin, Budget, Gate};
use crate::lists::{ListError, Lists, Recipient};

/// How the owner raises the cap; this API never does.
pub const HOW_TO_RAISE: &str = "Only the owner can raise the mail:broadcast budget cap: \
sign in as the owner, confirm with a passkey (step-up), then set a monthly cap for \
mail:broadcast under Admin > Costs. This API never changes caps.";

pub(super) fn list_err(e: ListError) -> CapError {
    match e {
        ListError::Cap(c) => c,
        other => CapError::Backend(format!("mail lists: {other}")),
    }
}

/// Recipient list, estimate and budget facts shared by dry-run and send.
pub(super) struct Plan {
    pub to: Vec<Recipient>,
    estimate: u64,
    budget: Budget,
}

impl Plan {
    pub fn over_cap(&self) -> bool {
        self.budget.spent.saturating_add(self.estimate) > self.budget.cap
    }
    pub fn facts(&self) -> Value {
        let mut v = json!({
            "count": self.to.len(), "estimate_micros": self.estimate,
            "cap_micros": self.budget.cap, "spent_micros": self.budget.spent,
            "over_cap": self.over_cap(),
        });
        if self.over_cap() || self.budget.cap == 0 {
            v["how_to_raise"] = HOW_TO_RAISE.into();
        }
        v
    }
}

pub(super) fn plan<H>(
    admin: &Admin<'_>,
    ctx: &Ctx<'_, H>,
    gate: &dyn Gate,
    slug: &str,
) -> Result<Plan, CapError> {
    let to = Lists::new(admin.sealer)
        .recipients(ctx, slug, &admin.base)
        .map_err(list_err)?;
    let estimate = (to.len() as u64).saturating_mul(admin.price_micros);
    Ok(Plan {
        to,
        estimate,
        budget: gate.budget(),
    })
}
