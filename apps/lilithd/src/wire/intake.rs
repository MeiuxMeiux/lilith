//! Intake plugin wiring (W5-07c): the routes over the host store and the [`Host`] they
//! ask: session cookie + `x-csrf-token`, `intake.manage` read live from RBAC, the
//! plugin's saved settings on every request (booking rules change at runtime), a kernel
//! token bucket for every public route, Anansi judging the two public forms ([`bot`]),
//! and the live pricing book (lilith-plugin-pricing's newest valid revision) as the
//! quote source. Admin moves land on the kernel audit chain in the same transaction
//! (the plugin's audit data is JSON already). Mounted at `/p/intake/*`.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap};
use lilith_anansi::{Anansi, Verdict};
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_kernel::limits::{Limit, RateLimit};
use lilith_plugin_intake::{AuditFn, Caller, Host, IntakeWeb};
use lilith_plugin_pricing::Books;
use lilith_pricing::{Policy, PriceBook};
use lilith_sdk::Plugin;
use lilith_store::{Store, Ulid};

#[path = "intake_accept.rs"]
pub mod accept;
#[path = "intake_bot.rs"]
pub mod bot;
#[path = "intake_mail.rs"]
pub mod contact;
#[path = "intake_tick.rs"]
pub mod tick;

/// Plugin id (also its table prefix, permission namespace and settings key).
pub const ID: &str = "intake";
/// Public requests per client: a burst of 20, then one every 2 seconds.
pub const PUBLIC_LIMIT: Limit = Limit {
    burst: 20,
    per_sec: 0.5,
};

/// Host services for the intake routes over lilithd's sessions and store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct IntakeHost {
    sessions: Sessions,
    store: Store,
    limit: RateLimit,
    guard: Anansi,
    books: Books,
    wiring: super::Wiring,
}

impl IntakeHost {
    pub fn new(sessions: Sessions, store: Store, wiring: super::Wiring) -> Result<Self, String> {
        let guard = bot::build(&store)?;
        let g = guard.clone(); // DS-14: no-JS forms get fields at page render
        wiring.bot_forms(Box::new(move |kind| bot::form(&g, kind)));
        let limit = crate::wire::anansi::limiter(PUBLIC_LIMIT);
        // Read-only use: `live()` never audits.
        let books = crate::wire::pricing::books(&store);
        Ok(Self {
            sessions,
            store,
            limit,
            guard,
            books,
            wiring,
        })
    }
}

impl Host for IntakeHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        Some(Caller {
            id: s.user.to_string(),
            csrf_ok: csrf.is_some_and(|c| ct_eq(c, &csrf_for(token))),
        })
    }

    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }

    fn settings(&self) -> Option<String> {
        settings(&self.store)
    }

    fn throttle(&self, req: &Request) -> Result<(), u64> {
        self.limit.check(req)
    }

    fn bot(&self, head: &Parts, fields: &[(String, String)]) -> Verdict {
        bot::judge(&self.guard, head, fields)
    }

    fn form(&self, kind: &str) -> Vec<(String, String)> {
        bot::form(&self.guard, kind)
    }

    fn prices(&self) -> Option<(PriceBook, Policy)> {
        let live = self.books.live().ok().flatten()?;
        Some((live.doc.book, live.doc.policy))
    }

    fn deliver(&self, c: &lilith_plugin_intake::Contact) -> Result<(), String> {
        let r = contact::deliver(&self.wiring, c, super::now_ms());
        r.inspect_err(|e| tracing::warn!(error = %e, inquiry = %c.inquiry, "contact not threaded"))
    }
    #[cfg(feature = "calendar")] // A1-07: the imported calendar's busy spans close days
    fn busy(&self, s: i64, e: i64) -> bool {
        super::calendar::feed::busy(&self.store, s, e)
    }
}

/// The plugin's newest saved settings JSON (read on every call).
pub fn settings(store: &Store) -> Option<String> {
    let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1";
    let row = store.read(|c| c.opt::<(String,)>(q, [ID]));
    row.ok().flatten().map(|r| r.0)
}

/// Admin moves: one kernel chain event on the change's own write connection.
fn audit() -> AuditFn {
    Arc::new(|c, actor, action, target, data| {
        crate::audit::append_on(c, actor, action, target, data)
    })
}

/// The intake plugin over `store`, every route wired (bare migrations if the guard
/// cannot be built, which only a malformed embedded policy could cause).
pub fn plugin(store: &Store, sessions: &Sessions, wiring: &super::Wiring) -> Arc<dyn Plugin> {
    match IntakeHost::new(sessions.clone(), store.clone(), wiring.clone()) {
        Ok(host) => accept::wrap(
            Arc::new(IntakeWeb::new(store.clone(), Arc::new(host), audit())),
            Arc::new(accept::Accepts::new(store, wiring)), // OH-30 accept relay
        ),
        Err(e) => {
            tracing::error!(error = %e, "intake guard failed; routes off");
            Arc::new(lilith_plugin_intake::IntakePlugin)
        }
    }
}
