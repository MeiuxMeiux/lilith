//! Community (wave 7). Card N7-01 adds [`comments`]: nested comments on any content
//! node with a configurable depth limit, an edit window with append-only revisions,
//! soft delete that keeps thread shape, `@handle` mentions stored as member ids and
//! per-node on/off inherited from the nearest ancestor. N7-04 adds [`moderation`]:
//! flags, queue, hold rules, bans and shadow limits, every action audited. N7-02 adds
//! [`votes`]: votes and reactions per section, cached counters, new/top/hot ranking.
//! N7-03 adds [`polls`]: poll blocks, member or PoW-gated guest ballots, cached counts.
//! N7-08 adds [`notify`]: reply and mention notifications, prefs, consented digests.
//! W4-04 adds [`web`]: `GET /c/{subject}?sort=..` and `POST /c/{subject}/vote` behind the
//! host's [`web::Gate`] (session, CSRF, live `community.vote`). W4-04d adds [`modweb`]:
//! the moderation queue, actions, hold rules and member flags over the same gate.
//!
//! Registration is compile-time only: the host lists `Community::new(comments)` in
//! its plugins. Tables start with `community_`, migrations are additive, routes mount
//! under `/p/community`. Disabled means inert; disabling never deletes data.

pub mod comments;
mod gate;
pub mod moderation;
pub mod modweb;
pub mod notify;
pub mod polls;
pub mod routes;
pub mod search;
pub mod votes;
pub mod web;

use std::fmt;
use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use comments::{Comment, Comments, Error, NewComment, Ports, Thread};
pub use moderation::{AuditEvent, HoldRules, ModPorts, QueueItem};
pub use notify::{DigestSink, Kind as NotifyKind, Notification, Notify, Pref, Prefs};
pub use polls::{NewPoll, Poll, PollError, Polls, Viewer};
pub use votes::{Mode, Rank, Tally, Target, Votes};
pub use web::{Gate, Voter};

/// The plugin. `Default` has nothing wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct Community {
    comments: Option<Comments>,
    gate: Option<Arc<dyn Gate>>,
}

impl Community {
    /// The plugin over the host's comments; the read route mounts.
    pub fn new(comments: Comments) -> Self {
        Self {
            comments: Some(comments),
            gate: None,
        }
    }

    /// Mount the public tree and vote routes behind the host's `gate`.
    pub fn with_gate(mut self, gate: Arc<dyn Gate>) -> Self {
        self.gate = Some(gate);
        self
    }
}

impl fmt::Debug for Community {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Community").finish_non_exhaustive()
    }
}

impl Plugin for Community {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![
            MigrationSrc {
                version: 1,
                sql: include_str!("../migrations/0001_init.sql"),
            },
            MigrationSrc {
                version: 2,
                sql: include_str!("../migrations/0002_moderation.sql"),
            },
            MigrationSrc {
                version: 3,
                sql: include_str!("../migrations/0003_votes.sql"),
            },
            MigrationSrc {
                version: 4,
                sql: include_str!("../migrations/0004_polls.sql"),
            },
            MigrationSrc {
                version: 5,
                sql: include_str!("../migrations/0005_notify.sql"),
            },
            MigrationSrc {
                version: 6,
                sql: include_str!("../migrations/0006_paths.sql"),
            },
        ]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "community ok" }));
        Some(match (&self.comments, &self.gate) {
            (Some(c), Some(g)) => r
                .merge(routes::router(c.clone()))
                .merge(web::router(c.clone(), g.clone()))
                .merge(modweb::router(c.clone(), g.clone())),
            (Some(c), None) => r.merge(routes::router(c.clone())),
            _ => r,
        })
    }
}
