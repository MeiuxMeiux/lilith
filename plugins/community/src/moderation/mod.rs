//! Moderation (card N7-04): member flags into a queue, hold-for-review rules applied at
//! post time, moderator actions (approve, hide, ban, unban, shadow-limit, lift) and
//! bans/shadow limits with expiry. Every moderator action is checked live against the
//! host's RBAC port and appended to the kernel audit chain (host-wired [`Audit`])
//! before it is applied. Nothing is deleted: hide sets `hidden_at`, approve flips the
//! status, sanctions are append-only rows (a lift is a new row; history is kept).

mod actions;
mod excerpt;
mod flags;
mod rules;
mod sanction;

use std::fmt;
use std::sync::Arc;

pub use excerpt::{excerpt, EXCERPT_CHARS};
pub use flags::{QueueItem, REASONS};
pub use rules::{HoldRules, DEFAULT_MENTIONS, DEFAULT_NEW_DAYS};

use crate::comments::{Comments, Error, Limiter, Result};

/// Live RBAC check: may this member moderate (moderator role or higher)? Read every call.
pub type CanModerate = Arc<dyn Fn(&str) -> bool + Send + Sync>;
/// When the account was created (ms since epoch); `None` = unknown (treated as new).
pub type JoinedAt = Arc<dyn Fn(&str) -> Option<i64> + Send + Sync>;
/// Append one event to the kernel audit chain (`lilith_kernel::audit::append`).
pub type Audit = Arc<dyn Fn(&AuditEvent<'_>) -> std::result::Result<(), String> + Send + Sync>;

/// One moderator action as recorded. `data` is a JSON document with the reason.
#[derive(Debug, Clone, Copy)]
pub struct AuditEvent<'a> {
    pub actor: &'a str,
    pub action: &'a str,
    pub target: &'a str,
    pub data: &'a str,
}

/// What the host wires in for moderation.
#[derive(Clone)]
pub struct ModPorts {
    pub can_moderate: CanModerate,
    pub joined_at: JoinedAt,
    pub audit: Audit,
}

/// Moderation state carried by [`Comments`]: ports plus the flag and shadow limiters.
pub(crate) struct ModState {
    ports: ModPorts,
    /// Flags per member: 10 an hour.
    flags: Limiter,
    /// Posts per shadow-limited member: 1 per 10 minutes (on top of the normal limit).
    shadow: Limiter,
}

impl fmt::Debug for ModPorts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModPorts").finish_non_exhaustive()
    }
}

impl fmt::Debug for ModState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModState").finish_non_exhaustive()
    }
}

impl Comments {
    /// Turn moderation on: hold rules apply to new posts, flags and actions work.
    pub fn with_moderation(mut self, ports: ModPorts) -> Self {
        let clock = self.ports.clock.clone();
        self.moderation = Some(Arc::new(ModState {
            ports,
            flags: Limiter::new(10, 3_600_000, clock.clone()),
            shadow: Limiter::new(1, 600_000, clock),
        }));
        self
    }

    /// Live: may `member` moderate? False when moderation is not wired.
    pub fn can_moderate(&self, member: &str) -> bool {
        self.moderation
            .as_ref()
            .is_some_and(|m| !member.is_empty() && (m.ports.can_moderate)(member))
    }

    fn mods(&self) -> Result<&ModState> {
        self.moderation.as_deref().ok_or(Error::NoModeration)
    }

    /// The moderation state after a live permission check on `actor`.
    fn moderator(&self, actor: &str) -> Result<&ModState> {
        let m = self.mods()?;
        if self.can_moderate(actor) {
            Ok(m)
        } else {
            Err(Error::Forbidden)
        }
    }

    /// Record one action on the audit chain; refusal there stops the action.
    fn audit(&self, m: &ModState, ev: AuditEvent<'_>) -> Result<()> {
        (m.ports.audit)(&ev).map_err(Error::Audit)
    }
}

/// Reason text checked: 1..=280 characters after trimming.
fn reason_ok(r: &str) -> Result<&str> {
    let r = r.trim();
    if r.is_empty() || r.chars().count() > 280 {
        return Err(Error::Bad("reason must be 1..=280 characters"));
    }
    Ok(r)
}
