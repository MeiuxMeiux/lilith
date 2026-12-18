//! Roadmap (card C6-08): a public now/next/later board.
//!
//! - [`card`] parses card files (pure, size-capped, id must match the file name);
//!   [`load`] reads one flat folder of them (regular files only, no symlinks).
//! - [`Board`] keeps items from cards and feature requests in `roadmap_items`;
//!   visibility defaults to private and only an explicit `Visibility: public` (or
//!   [`Board::set_public`]) publishes. Status changes show on the next render.
//! - Every public output ([`public`]: page, tag page, feed, API, search) starts from
//!   [`Board::public_items`]. Pages are skin blocks, so text is escaped by construction.
//! - Voting is off by default; on, one vote per member account per item (live member
//!   check, rate-limited), counted live.
//!
//! Registration is compile-time only. Tables start with `roadmap_`, migrations are
//! additive, routes mount under `/p/roadmap`. Disabled means inert; nothing deletes.

pub mod board;
pub mod card;
pub mod export;
pub mod feed;
pub mod load;
pub mod public;
pub mod routes;
pub mod status;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use board::{Board, Clock, Error, IsMember, Item, Limiter, Linked};
pub use card::{Card, Refusal, Status};
pub use load::{load_dir, Skipped};

/// The plugin. `Default` has no board wired (manifest and contract checks only).
#[derive(Debug, Default, Clone)]
pub struct Roadmap {
    board: Option<Board>,
}

impl Roadmap {
    /// The plugin over the host's board; its public routes mount.
    pub fn new(board: Board) -> Self {
        Self { board: Some(board) }
    }
}

impl Plugin for Roadmap {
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
                sql: include_str!("../migrations/0002_origins.sql"),
            },
        ]
    }
    /// One admin panel, the ideas board with votes (`li-roadmap`, ui/admin/roadmap).
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        vec![lilith_sdk::Panel {
            id: "roadmap".into(),
            title: "Ideas".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "roadmap ok" }));
        Some(match &self.board {
            Some(b) => r.merge(routes::router(b.clone())),
            None => r,
        })
    }
}
