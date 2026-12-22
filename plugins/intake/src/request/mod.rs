//! Request-and-confirm mode (DS-12): someone asks for a date span, the owner holds,
//! accepts or declines it. No price is needed (the quote flow stays for those who use
//! it). Guards: live rules (lead time, horizon, weekdays, blackouts, length), open and
//! hourly limits per address, a day cap and an overlap guard with buffer, refused
//! again by a database trigger unless the owner overrides. Holds expire on time
//! ([`crate::Intake::expire_holds`], and before every write). Every move appends to
//! `intake_request_log`, which is also the outbox: a reader polls
//! [`crate::Intake::request_feed`] after its cursor and acts on `accept` (event,
//! calendar entry, mail) with no dependency on this plugin.

mod act;
mod change;
mod change_tx;
mod change_undo;
pub(crate) mod form; // DS-14 no-JS posts
mod guard;
mod model;
mod read;
mod remind;
mod rules;
mod setup;
mod setup_view;
mod span;
mod submit;
mod thread;
mod tx;
mod web;
mod web_admin;
mod web_preset;

pub use act::{After, ReqMove};
pub use change::Correction;
pub use change_undo::Change;
pub use guard::Shared;
pub use model::{req_next, NewRequest, ReqAction, ReqEvent, ReqStatus, Request};
pub use model::{REQ_STATUSES, REQ_TRANSITIONS};
pub use read::MAX_LIST;
pub use remind::Notice;
pub use rules::{req_rules_from, ReqRules};
pub use setup::{SetupAudit, SetupStep, DEFAULT_PRESET};
pub use setup_view::SetupView;
pub use submit::{MAX_DETAIL, MAX_DETAILS, MAX_EMAIL, MAX_NAME};
pub use thread::{phone_key, ThreadMsg, MAX_THREAD_BODY};
pub use web::{DETAIL_KEYS, MAX_REQUEST_BODY};
pub use web_admin::READ_PERM;

pub(crate) use web::router;
