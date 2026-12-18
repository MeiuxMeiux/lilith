//! [`Lifecycle`]: the guarded, sorted rule set for one bucket, plus the retention
//! a provider age rule cannot express (`needs_human`).

use super::{Action, LifecycleError, Result, Rule};
use crate::naming::{validate_bucket, BucketKind};

/// The rule set for one bucket, sorted by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lifecycle {
    bucket: String,
    kind: BucketKind,
    rules: Vec<Rule>,
}

impl Lifecycle {
    /// Validate and sort. In media and backups buckets an expiry may only target `tmp/`.
    pub fn build(bucket: &str, kind: BucketKind, mut rules: Vec<Rule>) -> Result<Self> {
        validate_bucket(bucket)?;
        if !bucket.ends_with(&format!("-{}", kind.suffix())) {
            return Err(LifecycleError::KindMismatch {
                bucket: bucket.into(),
                kind: kind.suffix(),
            });
        }
        let guarded = matches!(kind, BucketKind::Media | BucketKind::Backups);
        if let Some(r) = rules
            .iter()
            .find(|r| guarded && r.action() == Action::Expire && r.prefix() != "tmp/")
        {
            return Err(LifecycleError::Guard {
                id: r.id().into(),
                prefix: r.prefix().into(),
                why: "media and backups buckets only expire tmp/",
            });
        }
        rules.sort_by(|a, b| a.id().cmp(b.id()));
        if let Some(w) = rules.windows(2).find(|w| w[0].id() == w[1].id()) {
            return Err(LifecycleError::DuplicateId(w[0].id().into()));
        }
        Ok(Self {
            bucket: bucket.into(),
            kind,
            rules,
        })
    }

    /// The PLAN §9 policy for `kind`.
    pub fn desired(bucket: &str, kind: BucketKind) -> Result<Self> {
        let mut rules = vec![
            Rule::new("multipart-abort", "", Action::AbortMultipart, 1)?,
            Rule::new("tmp-expire", "tmp/", Action::Expire, 1)?,
        ];
        if kind == BucketKind::Private {
            rules.push(Rule::new(
                "rejected-expire",
                "rejected/",
                Action::Expire,
                30,
            )?);
        }
        Self::build(bucket, kind, rules)
    }

    pub fn bucket(&self) -> &str {
        &self.bucket
    }
    pub fn kind(&self) -> BucketKind {
        self.kind
    }
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// Retention a provider age rule cannot express; a keeper decides how it runs.
    pub fn needs_human(&self) -> Vec<&'static str> {
        match self.kind {
            BucketKind::Backups => vec![
                "backups-retain: keep 7 daily, 4 weekly, 6 monthly (GFS) is not an age rule; \
                 no rule is set and nothing is deleted until a keeper decides how pruning runs",
            ],
            BucketKind::Dl => vec![
                "installers-keep: keep the last 5 versions per channel plus every tagged \
                 stable is not an age rule; no rule is set and nothing is deleted until a \
                 keeper decides how pruning runs",
            ],
            BucketKind::Media | BucketKind::Private => Vec::new(),
        }
    }
}
