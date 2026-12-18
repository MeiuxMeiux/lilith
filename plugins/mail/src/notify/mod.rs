//! Notifications: per-user switches by kind and channel, role defaults, and the jobs
//! that turn events into outbox rows (daily digest, weekly progress note, reminders).
//!
//! - Every message goes through [`crate::send::enqueue`], so the drain's kill switch,
//!   rate limits and test mode ([`crate::send::testmode`]) apply unchanged.
//! - [`prefs`]: switches. No row = the role default; a kind can be locked on for a user
//!   while one of their bookings is affected ([`Kind::locks_when_affected`]).
//! - [`deliver`]: notify-all for one notice; one outbox row per wanting recipient.
//! - [`digest`]: daily digest, never sent when it has nothing to say.
//! - [`progress`]: the owner writes the weekly note; the app sends it.
//! - [`remind`]: reminders at configurable offsets, once each (outbox idempotency key).
//! - [`log`]: one `mail_notify_log` row per decision (sent or skipped, never deleted).
//!
//! Addresses are passed in by the host per call and sealed by the outbox; this module
//! stores user ids only. Only the mail channel exists so far.

pub mod deliver;
pub mod digest;
pub mod log;
pub mod prefs;
pub mod progress;
pub mod remind;

pub use deliver::{notify_all, Notice, Recipient, Tally};

/// Job kinds the host schedules (wired like `mail.send`).
pub const JOB_DIGEST: &str = "mail.notify.digest";
pub const JOB_WEEKLY: &str = "mail.notify.weekly";
pub const JOB_REMIND: &str = "mail.notify.remind";

/// Delivery channel. Mail only for now; stored as text so more can follow.
pub const CHANNEL_MAIL: &str = "mail";

/// A notification kind (stored as its string).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    BookingNew,
    BookingCancel,
    Waitlist,
    PickupChange,
    Payment,
    DigestDaily,
    ProgressWeekly,
    Reminder,
}

/// Every kind, in display order.
pub const KINDS: [Kind; 8] = [
    Kind::BookingNew,
    Kind::BookingCancel,
    Kind::Waitlist,
    Kind::PickupChange,
    Kind::Payment,
    Kind::DigestDaily,
    Kind::ProgressWeekly,
    Kind::Reminder,
];

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::BookingNew => "booking.new",
            Kind::BookingCancel => "booking.cancel",
            Kind::Waitlist => "waitlist",
            Kind::PickupChange => "pickup.change",
            Kind::Payment => "payment",
            Kind::DigestDaily => "digest.daily",
            Kind::ProgressWeekly => "progress.weekly",
            Kind::Reminder => "reminder",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        KINDS.into_iter().find(|k| k.as_str() == s)
    }
    /// A kind a user cannot switch off while one of their bookings is affected.
    pub fn locks_when_affected(self) -> bool {
        self == Kind::PickupChange
    }
}

/// Who the default is for: staff (owner/admin roles) or a customer (guardian).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Staff,
    Customer,
}

impl Role {
    /// Default switch for `kind`. Customers get only what concerns their own bookings.
    pub fn default_on(self, kind: Kind) -> bool {
        use Kind::*;
        match self {
            Role::Staff => !matches!(kind, Reminder),
            Role::Customer => !matches!(kind, DigestDaily | ProgressWeekly),
        }
    }
    /// Default send time in minutes after local midnight (digest 18:00).
    pub fn default_at(self, kind: Kind) -> Option<i64> {
        (kind == Kind::DigestDaily).then_some(18 * 60)
    }
}
