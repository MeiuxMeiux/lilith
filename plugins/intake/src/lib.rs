//! Intake (W5-07a, library half): inquiry -> quote -> booking -> project.
//!
//! - [`Intake::submit`] stores a public-form inquiry; the host's bot check verdict
//!   (`lilith-anansi`) decides new, new + flagged, or spam (kept, never dropped).
//! - [`Intake::quote`] prices with `lilith-pricing` and freezes the quote as an
//!   insert-only revision (integer cents, an expiry); triggers refuse UPDATE/DELETE.
//! - [`Intake::book`] takes a slot under the booking rules, read live from the saved
//!   settings on every call: owner tz, working hours per weekday, blocked dates, slot
//!   length, lead time, max per day. Status, expiry, rules, day cap, overlap check and
//!   inserts share one `BEGIN IMMEDIATE`; a trigger and a unique index refuse overlaps
//!   at the database level too. Booking opens the project link row.
//! - Status moves only through [`TRANSITIONS`] (data); anything else is
//!   [`IntakeError::Illegal`]. Every change appends an event row in the same tx.
//! - Own tables only (`intake_`), migrations additive, disabled = inert, disabling never
//!   deletes. No outbound HTTP, no mail.
//! - W5-07b routes ([`IntakeWeb`], `web*`) under `/p/intake`: the public inquiry form,
//!   free slots, the quote link (random 128-bit token, hash stored) and booking; the
//!   audited admin routes behind `intake.manage`. The host wires them (W5-07c).
//! - DS-12 [`request`]: request-and-confirm mode (requests, holds, availability,
//!   blackouts, overlap guard, no price needed); its log is the outbox for accepts.

mod book;
pub mod engine; // booking engine 2026-12-15
mod error;
pub mod inquiry; // DS-20 contact form
mod intake;
mod machine;
mod model;
mod quote;
mod read;
pub mod request;
mod rules;
mod slot;
mod tx;
mod web;
mod web_admin;
mod web_badge;
mod web_gate;
mod web_host;
mod web_page;
mod web_public;
mod web_quote;
mod web_token;

use lilith_sdk::{MigrationSrc, Plugin};

pub use error::{IntakeError, Result};
pub use inquiry::Contact;
pub use intake::Intake;
pub use machine::{next, Action, Status, Transition, ACTIONS, STATUSES, TRANSITIONS};
pub use model::{system_clock, Booking, Clock, Event, Inquiry, NewInquiry, QuoteRev, Settings};
pub use model::{MAX_CONTACT, MAX_NEED, MAX_SOURCE};
pub use quote::MAX_VALID_MS;
pub use request::READ_PERM;
pub use rules::{rules_from, Rules, WEEKDAYS};
pub use slot::{check as check_slot, Slot};
pub use web::IntakeWeb;
pub use web_host::{AuditFn, Caller, Host, MANAGE_PERM};
pub use web_token::TOKEN_LEN;

/// Migration plugin id (tables start with `intake_`).
pub const PLUGIN: &str = "intake";

/// The plugin, unwired: migrations, settings schema and `/ping` (manifest and contract
/// checks). The host mounts [`IntakeWeb`] instead, built on its store.
#[derive(Debug, Default, Clone, Copy)]
pub struct IntakePlugin;

impl Plugin for IntakePlugin {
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
                sql: include_str!("../migrations/0002_tokens.sql"),
            },
            MigrationSrc {
                version: 3,
                sql: include_str!("../migrations/0003_requests.sql"),
            },
            MigrationSrc {
                version: 4,
                sql: include_str!("../migrations/0004_changes.sql"),
            },
            MigrationSrc {
                version: 5,
                sql: include_str!("../migrations/0005_reminders.sql"),
            },
            MigrationSrc {
                version: 6,
                sql: include_str!("../migrations/0006_setup.sql"),
            },
            MigrationSrc {
                version: 7,
                sql: include_str!("../migrations/0007_thread.sql"),
            },
        ]
    }
    fn settings_schema(&self) -> Option<&'static str> {
        Some(include_str!("../settings.schema.json"))
    }
    /// One admin panel, the booking inbox and calendar (`li-booking`, ui/admin/booking).
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        vec![lilith_sdk::Panel {
            id: "booking".into(),
            title: "Booking".into(),
        }]
    }
    fn routes(&self) -> Option<axum::Router> {
        Some(web::ping())
    }
}
