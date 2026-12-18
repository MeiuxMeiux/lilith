//! Mail: an outbox drained to Postmark through `lilith-egress` (card M8-01).
//!
//! Registration is compile-time only. Tables start with `mail_`, migrations are
//! additive, rows are never deleted; disabled means inert. Routes and jobs get no Ctx,
//! so the host wires each one:
//! - `mail.send` -> [`send::drain`] ([`Mail::with_runner`]); `mail.backfill` ->
//!   [`send::backfill`] ([`Mail::with_backfill`], M8-04c: addresses sealed, [`addr`]).
//! - [`templates`] (M8-03a): skin-aware email; a missing variable holds the row.
//! - [`hooks`] (M8-02): Postmark webhooks + inbound mail ([`Mail::with_hooks`]).
//! - [`lists`] (M8-04a): double opt-in, one-click unsubscribe ([`Mail::with_lists`]).
//! - [`admin`] (M8-05a): admin JSON API behind a host [`admin::Gate`] ([`Mail::with_admin`]).
//! - [`notify`] (DD-15): per-user switches + jobs; `/api/notify/me` rides the admin runner.

pub mod addr;
pub mod admin;
pub mod boxes;
pub mod hooks;
pub mod lists;
pub mod notify;
pub mod send;
pub mod templates;

use std::{fmt, sync::Arc};

use axum::Router;
use lilith_sdk::{JobHandler, MigrationSrc, Panel, Plugin};
/// Job kind that drains the outbox.
pub const JOB_SEND: &str = "mail.send";
/// Job kind that seals legacy plaintext addresses (idempotent, one-shot).
pub const JOB_BACKFILL: &str = "mail.backfill";

/// Additive migrations, version = position (1-based).
const MIGRATIONS: [&str; 8] = [
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_hooks.sql"),
    include_str!("../migrations/0003_lists.sql"),
    include_str!("../migrations/0004_sealed.sql"),
    include_str!("../migrations/0005_broadcasts.sql"),
    include_str!("../migrations/0006_boxes.sql"),
    include_str!("../migrations/0007_sendas.sql"),
    include_str!("../migrations/0008_notify.sql"),
];

type Runner = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// The plugin. Without a runner, `mail.send` fails loudly instead of dropping mail.
#[derive(Clone, Default)]
pub struct Mail {
    runner: Option<Runner>,
    backfill: Option<Runner>,
    hooks: Option<hooks::Runner>,
    lists: Option<lists::Runner>,
    admin: Option<admin::Runner>,
    limit: Arc<hooks::Window>,
    product: Option<Arc<str>>, // [`Mail::with_product`], the confirm page's words
}

impl Mail {
    /// Host wiring: `run(payload)` drains the outbox once (see [`send::drain`]).
    pub fn with_runner(run: impl Fn(&str) -> Result<(), String> + Send + Sync + 'static) -> Self {
        Self {
            runner: Some(Arc::new(run)),
            ..Self::default()
        }
    }

    /// Host wiring: `run(payload)` calls [`send::backfill::run`] with the plugin's `Ctx`.
    pub fn with_backfill(
        mut self,
        run: impl Fn(&str) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        self.backfill = Some(Arc::new(run));
        self
    }

    /// Host wiring for the webhook routes: `run(call)` is normally [`hooks::handle`].
    pub fn with_hooks(
        mut self,
        run: impl Fn(hooks::Call) -> hooks::Reply + Send + Sync + 'static,
    ) -> Self {
        self.hooks = Some(Arc::new(run));
        self
    }

    /// Host wiring for the public list routes: `run(call)` is normally [`lists::handle`].
    pub fn with_lists(
        mut self,
        run: impl Fn(lists::Call) -> lists::Reply + Send + Sync + 'static,
    ) -> Self {
        self.lists = Some(Arc::new(run));
        self
    }

    /// Host wiring for the admin API: `run(call)` is normally [`admin::handle`].
    pub fn with_admin(
        mut self,
        run: impl Fn(admin::Call) -> admin::Reply + Send + Sync + 'static,
    ) -> Self {
        self.admin = Some(Arc::new(run));
        self
    }
}

impl fmt::Debug for Mail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mail")
            .field("runner", &self.runner.is_some())
            .field("hooks", &self.hooks.is_some())
            .field("lists", &self.lists.is_some())
            .field("admin", &self.admin.is_some())
            .finish()
    }
}

impl Plugin for Mail {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        MIGRATIONS
            .iter()
            .zip(1..)
            .map(|(sql, version)| MigrationSrc { version, sql })
            .collect()
    }
    /// One admin panel, `li-admin-mail` (ui/admin/mail): inbox, mailboxes, compose.
    fn panels(&self) -> Vec<Panel> {
        vec![Panel {
            id: "mail".into(),
            title: "Mail".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = hooks::router(self.hooks.clone(), self.limit.clone());
        let r = lists::mount(r, self);
        Some(admin::mount(r, self.admin.clone()))
    }
    fn jobs(&self) -> Vec<JobHandler> {
        let wire = |kind: &'static str, run: Option<Runner>| {
            JobHandler::new(kind, move |payload| match &run {
                Some(r) => r(payload),
                None => Err(format!("{kind} runner is not wired by the host")),
            })
        };
        vec![
            wire(JOB_SEND, self.runner.clone()),
            wire(JOB_BACKFILL, self.backfill.clone()),
        ]
    }
}
