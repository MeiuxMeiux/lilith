//! Diff-first apply. `yes = false` is a dry run: no request is built or sent. With yes,
//! a human-scope token is required and one signed `PUT /<bucket>?lifecycle=` goes
//! through egress under the bucket's paid class-A capability.

use super::{render, LifecycleError, Plan, Provider, Result, Target};
use crate::naming::{ProvisionToken, TokenScope};
use crate::r2::errors;

/// What apply did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// No `yes`: nothing built, nothing sent, nothing changed.
    DryRun,
    /// The plan has no changes; nothing sent.
    Unchanged,
    /// The provider accepted the new configuration.
    Written { status: u16 },
}

/// Apply `plan` to `target`. Order: dry run first (even with an agent token), then the
/// human-scope check, then bucket match, then no-op; only then one request.
pub async fn apply(plan: &Plan, yes: bool, token: ProvisionToken, t: &Target) -> Result<Applied> {
    if !yes {
        return Ok(Applied::DryRun);
    }
    if token.scope != TokenScope::Human {
        return Err(LifecycleError::NotHumanScope(token.scope));
    }
    let bucket = plan.desired().bucket();
    if bucket != t.engine.bucket {
        return Err(LifecycleError::BucketMismatch {
            plan: bucket.into(),
            target: t.engine.bucket.clone(),
        });
    }
    if plan.is_noop() {
        return Ok(Applied::Unchanged);
    }
    let req = t.request(&render(plan.desired(), t.provider))?;
    let resp = t.egress.send(req).await.map_err(errors::from_egress)?;
    match resp.status {
        200..=299 => Ok(Applied::Written {
            status: resp.status,
        }),
        _ => {
            let e = errors::from_response(&resp, bucket);
            Err(match t.provider {
                Provider::R2 => e,
                Provider::Gcs => crate::gcs::errors::reword(e),
            }
            .into())
        }
    }
}
