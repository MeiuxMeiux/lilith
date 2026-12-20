//! Mail admin API (card M8-05a): JSON routes for the admin UI (M8-05b).
//!
//! - Routes get no Ctx and no session: the host wires [`crate::Mail::with_admin`] to
//!   [`handle`], passing a [`Gate`] that resolves the kernel session (or an agent bearer
//!   token) and checks RBAC live in the database on every call.
//! - Every mutating route needs a valid CSRF token (sessions); agents never send broadcasts.
//! - Broadcast send is refused (nothing enqueued) when the estimate would pass the
//!   `mail:broadcast` cap: 401 + `WWW-Authenticate: StepUp` without a fresh step-up,
//!   403 `cap_exceeded` with one. Caps are raised only by the owner (ledger, K1-08b), never here.
//! - Deliverability is a checklist of human instructions: no DNS lookup, no egress call.
//! - Addresses are masked unless the caller holds [`PERM_ADDRESSES`]; sealed outbox
//!   addresses are opened through the Sealer only for that response.

mod broadcast;
mod compose;
mod deliver;
mod handle;
mod inbox;
mod me;
mod op;
mod plan;
mod preview;
mod reply;
pub(crate) mod route;
mod test_mode;

pub use handle::handle;
pub use op::Op;
pub use plan::HOW_TO_RAISE;
pub use reply::{mask, Reply};
pub use route::{mount, Call, Runner};

use crate::lists::Sealer;
use crate::templates::{Mailer, Template};

/// Read the inbox, outbox and deliverability checklist.
pub const PERM_VIEW: &str = "mail.view";
/// Compose a single transactional mail.
pub const PERM_SEND: &str = "mail.send";
/// Draft, dry-run and send broadcasts.
pub const PERM_BROADCAST: &str = "mail.broadcast";
/// See full addresses instead of masked ones.
pub const PERM_ADDRESSES: &str = "mail.read_addresses";

/// Estimated provider price per broadcast mail, in micro-dollars (an estimate only;
/// the ledger charges the real price at send).
pub const PRICE_MICROS: u64 = 1_250;

/// The request credentials the route hands to the host. `Debug` never prints them.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Head {
    pub cookie: Option<String>,
    pub bearer: Option<String>,
    pub csrf: Option<String>,
}

impl std::fmt::Debug for Head {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Head")
            .field("cookie", &self.cookie.is_some())
            .field("bearer", &self.bearer.is_some())
            .field("csrf", &self.csrf.is_some())
            .finish()
    }
}

/// Who is calling, resolved live by the host for this one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    Nobody,
    /// A scoped agent token (minted by an admin).
    Agent {
        id: String,
    },
    /// A signed-in human. `csrf_ok`: the presented CSRF token matches the session;
    /// `stepped_up`: passkey step-up within the last 5 minutes.
    User {
        id: String,
        csrf_ok: bool,
        stepped_up: bool,
    },
}

/// The `mail:broadcast` budget for the current period, in micro-dollars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Budget {
    pub cap: u64,
    pub spent: u64,
}

/// Host side of authorization. Implemented over lilith-auth sessions, agent tokens,
/// RBAC and the ledger; tests use a fake.
pub trait Gate: Send + Sync {
    /// Resolve the session cookie or bearer token (live, never cached).
    fn who(&self, head: &Head) -> Who;
    /// Live RBAC check of `perm` for `who` (agents: their scopes).
    fn can(&self, who: &Who, perm: &str) -> bool;
    /// Current `mail:broadcast` cap and spend (read-only; never raised here).
    fn budget(&self) -> Budget;
}

/// Admin configuration plus the injected sealer.
pub struct Admin<'s> {
    pub sealer: &'s dyn Sealer,
    /// Templates for compose; `None` = plain text compose only.
    pub mailer: Option<&'s Mailer>,
    /// Definitions the mailer was built from (catalog schema); `None` = the builtins.
    pub templates: Option<&'s [Template]>,
    /// Sender address for compose and broadcasts (from config).
    pub from: String,
    /// Sending domain the deliverability checklist describes (from config).
    pub domain: String,
    /// Absolute plugin mount URL, for `List-Unsubscribe` (from config).
    pub base: String,
    pub price_micros: u64,
}

impl<'s> Admin<'s> {
    pub fn new(sealer: &'s dyn Sealer, from: &str, domain: &str, base: &str) -> Self {
        Self {
            sealer,
            mailer: None,
            templates: None,
            from: from.into(),
            domain: domain.into(),
            base: base.into(),
            price_micros: PRICE_MICROS,
        }
    }

    pub fn with_mailer(mut self, m: &'s Mailer) -> Self {
        self.mailer = Some(m);
        self
    }

    /// The definitions passed to `Mailer::new`, when they are not the builtins.
    pub fn with_templates(mut self, t: &'s [Template]) -> Self {
        self.templates = Some(t);
        self
    }
}

impl std::fmt::Debug for Admin<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Admin")
            .field("domain", &self.domain)
            .finish_non_exhaustive()
    }
}
