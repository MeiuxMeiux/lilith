//! Declarative bucket lifecycle (PLAN §9), rendered to R2 (S3 XML) and GCS (XML
//! interop) rule documents, shown as a diff first, applied only on an explicit yes.
//!
//! Only what provider age rules express safely is a rule: `tmp/` expires after 1 day,
//! incomplete multipart uploads abort after 1 day, `-private` `rejected/` expires after
//! 30 days. Backups GFS (7/4/6) and installer retention (last 5 + tagged stable) are not
//! age rules; they appear in the plan as `needs_human` lines and nothing deletes them.
//! An expiry on the whole bucket, on a `backups`/`media` prefix, or anywhere but `tmp/`
//! in a media/backups bucket is refused when the rule set is built.
//!
//! [`apply`] with `yes = false` returns [`Applied::DryRun`] and sends nothing; with yes it
//! needs a `TokenScope::Human` token and PUTs `?lifecycle` through egress under the
//! bucket's paid class-A capability (a $0 cap refuses).

mod apply;
mod diff;
mod model;
mod render;
mod set;
mod target;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_apply;
#[cfg(test)]
mod tests_fx;
mod xml;

pub use apply::{apply, Applied};
pub use diff::{diff, Change, Plan};
pub use model::{Action, Rule, MAX_DAYS};
pub use render::{render, render_gcs, render_r2};
pub use set::Lifecycle;
pub use target::{Provider, Target};

use crate::naming::{NamingError, TokenScope};
use crate::StorageError;

/// Typed lifecycle failures.
#[derive(Debug, thiserror::Error)]
pub enum LifecycleError {
    /// A rule would expire data this policy never lets a provider delete.
    #[error("lifecycle guard: rule {id:?} on prefix {prefix:?} refused: {why}")]
    Guard {
        id: String,
        prefix: String,
        why: &'static str,
    },
    #[error("rule {0:?}: days must be 1 to {MAX_DAYS}")]
    BadDays(String),
    #[error("rule id {0:?}: use 1-64 of [a-z0-9-]")]
    BadId(String),
    #[error("prefix {0:?}: empty, or [a-z0-9._-] segments each ending in '/'")]
    BadPrefix(String),
    #[error("duplicate rule id {0:?}")]
    DuplicateId(String),
    #[error("bucket {bucket:?} is not a {kind} bucket")]
    KindMismatch { bucket: String, kind: &'static str },
    #[error(transparent)]
    Naming(#[from] NamingError),
    #[error("apply refused: a human-scope token is required, got {0:?}")]
    NotHumanScope(TokenScope),
    #[error("plan is for {plan:?} but the target bucket is {target:?}")]
    BucketMismatch { plan: String, target: String },
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Result alias for this module.
pub type Result<T> = std::result::Result<T, LifecycleError>;
