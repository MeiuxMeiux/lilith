//! The create gate. It authorizes, it does not create: no provider, no egress, no I/O.
//! A later CLI/adapter takes the returned [`CreateApproval`] and does the human-run steps.

use super::{validate_bucket, NamingError, Plan, Result};

/// Who a provisioning token belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenScope {
    /// Minted for an agent; may read plans, never create buckets.
    Agent,
    /// Held by a human after passkey sign-in; required to create.
    Human,
}

/// The caller's token, reduced to its scope. Holds no secret material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvisionToken {
    pub scope: TokenScope,
}

/// Proof that a plan passed the gate. Only [`authorize_create`] builds one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateApproval {
    plan: Plan,
}

impl CreateApproval {
    /// The approved plan.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
}

/// Approve `plan` for creation: `yes` must be true and `token` human-scoped.
/// Checks yes first, so a missing flag is reported even with an agent token; then
/// re-validates every bucket name, since `Plan` fields are public.
pub fn authorize_create(plan: &Plan, yes: bool, token: ProvisionToken) -> Result<CreateApproval> {
    if !yes {
        return Err(NamingError::MissingYes);
    }
    if token.scope != TokenScope::Human {
        return Err(NamingError::NotHumanScope(token.scope));
    }
    for b in &plan.buckets {
        validate_bucket(&b.name)?;
    }
    Ok(CreateApproval { plan: plan.clone() })
}
