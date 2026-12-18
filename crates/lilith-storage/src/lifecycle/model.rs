//! The typed rule model and its guards. Rules are built only through [`Rule::new`]
//! and rule sets only through [`Lifecycle::build`], so every guard runs at build time.

use super::{LifecycleError, Result};

/// Largest age a rule may carry (ten years).
pub const MAX_DAYS: u32 = 3650;

/// What a rule does once its age is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Delete objects under the prefix `days` after creation.
    Expire,
    /// Abort multipart uploads under the prefix `days` after initiation (never touches
    /// completed objects).
    AbortMultipart,
}

/// One provider age rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    id: String,
    prefix: String,
    action: Action,
    days: u32,
}

const PROTECTED: [&str; 2] = ["backups", "media"];

fn valid_prefix(p: &str) -> bool {
    p.is_empty()
        || p.strip_suffix('/').is_some_and(|body| {
            body.split('/').all(|seg| {
                !seg.is_empty()
                    && !seg.starts_with('.')
                    && seg.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)
                    })
            })
        })
}

impl Rule {
    /// Build a rule; refuses bad ids/prefixes/days and any expiry on the whole bucket
    /// or on a prefix with a `backups` or `media` segment.
    pub fn new(id: &str, prefix: &str, action: Action, days: u32) -> Result<Self> {
        let id_ok = (1..=64).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !id_ok {
            return Err(LifecycleError::BadId(id.into()));
        }
        if !valid_prefix(prefix) {
            return Err(LifecycleError::BadPrefix(prefix.into()));
        }
        if !(1..=MAX_DAYS).contains(&days) {
            return Err(LifecycleError::BadDays(id.into()));
        }
        let guard = |why| LifecycleError::Guard {
            id: id.into(),
            prefix: prefix.into(),
            why,
        };
        if action == Action::Expire {
            if prefix.is_empty() {
                return Err(guard("an expiry may never cover the whole bucket"));
            }
            if prefix.split('/').any(|s| PROTECTED.contains(&s)) {
                return Err(guard("backups and media prefixes never expire"));
            }
        }
        Ok(Self {
            id: id.into(),
            prefix: prefix.into(),
            action,
            days,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn prefix(&self) -> &str {
        &self.prefix
    }
    pub fn action(&self) -> Action {
        self.action
    }
    pub fn days(&self) -> u32 {
        self.days
    }

    /// One human-readable sentence, e.g. `expire objects under tmp/ after 1 day`.
    pub fn describe(&self) -> String {
        let scope = match self.prefix.as_str() {
            "" => "anywhere in the bucket".to_string(),
            p => format!("under {p}"),
        };
        let unit = if self.days == 1 { "day" } else { "days" };
        let what = match self.action {
            Action::Expire => "expire objects",
            Action::AbortMultipart => "abort incomplete multipart uploads",
        };
        format!("{what} {scope} after {} {unit}", self.days)
    }
}
