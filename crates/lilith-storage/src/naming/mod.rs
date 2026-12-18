//! Bucket naming and the provisioning plan (PLAN §9).
//!
//! Every product gets `<product>-{media,dl,backups,private}`. [`plan`] validates and
//! derives them and returns what a human must create and approve, as deterministic JSON.
//! [`authorize_create`] is the only gate toward creation: it needs an explicit yes plus a
//! human-scope token, and it never calls a provider; this module has no network code.

mod create;
mod json;
mod plan;
mod rules;
#[cfg(test)]
mod tests;

pub use create::{authorize_create, CreateApproval, ProvisionToken, TokenScope};
pub use plan::{plan, BucketKind, BucketPlan, Plan};
pub use rules::{product_slug, validate_bucket, Rule};

/// Typed naming and provisioning failures.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NamingError {
    /// A bucket (or product) name broke a provider naming rule.
    #[error("invalid bucket name {name:?}: {rule}")]
    Invalid { name: String, rule: Rule },
    /// Create was asked for without the explicit yes flag.
    #[error("create refused: explicit --yes is required")]
    MissingYes,
    /// Create was asked for with a token that is not human-scoped.
    #[error("create refused: a human-scope token is required, got {0:?}")]
    NotHumanScope(TokenScope),
}

/// Result alias for this module.
pub type Result<T> = std::result::Result<T, NamingError>;
