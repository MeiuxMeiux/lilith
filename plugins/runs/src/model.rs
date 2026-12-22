//! Types: seat states, errors, the frozen seat row and a run row.

use lilith_store::{FromRow, Row};
use serde::Serialize;

/// Milliseconds since the epoch, injectable for tests.
pub type Clock = std::sync::Arc<dyn Fn() -> i64 + Send + Sync>;

/// Seat states (addendum §4). `held` expires at `hold_until`.
pub const STATES: [&str; 6] = [
    "held",
    "pending_checks",
    "confirmed",
    "waitlisted",
    "cancelled",
    "rain_checked",
];
/// States that occupy a seat (held only while unexpired).
pub const LIVE: &str = "('held','pending_checks','confirmed')";

#[derive(Debug)]
pub enum Error {
    Invalid(String),
    /// `booking_enabled` on the config route: the Readiness switch owns it.
    UseReadiness,
    Unknown,
    /// Booking switch off, run closed, cancelled or already started.
    Closed,
    Full,
    /// The run would overlap another booking of the same resource; the run's local day.
    Overlap(String),
    /// The dependent already holds a live seat on this run.
    Duplicate,
    NotGuardian,
    /// Requirement providers that said no.
    Gate(Vec<String>),
    Expired,
    Coupon,
    AddonFull,
    /// The move is not legal from the seat's state.
    State,
    Store(lilith_store::Error),
}

impl Error {
    /// The word the portal and admin panel map to plain language.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid",
            Self::UseReadiness => "use_readiness",
            Self::Unknown => "not_found",
            Self::Closed => "booking_closed",
            Self::Full => "full",
            Self::Overlap(_) => "overlap",
            Self::Duplicate => "already_booked",
            Self::NotGuardian => "not_guardian",
            Self::Gate(_) => "requirements",
            Self::Expired => "hold_expired",
            Self::Coupon => "coupon_invalid",
            Self::AddonFull => "addon_full",
            Self::State => "bad_state",
            Self::Store(_) => "store",
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(m) => write!(f, "invalid: {m}"),
            Self::Overlap(day) => write!(f, "overlaps another booking on {day}"),
            Self::Gate(n) => write!(f, "requirements not met: {}", n.join(", ")),
            Self::Store(e) => write!(f, "store: {e}"),
            e => f.write_str(e.word()),
        }
    }
}

impl std::error::Error for Error {}

impl From<lilith_store::Error> for Error {
    fn from(e: lilith_store::Error) -> Self {
        Self::Store(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A seat with its prices frozen at hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seat {
    pub id: String,
    pub run: String,
    pub dependent: String,
    pub guardian: String,
    pub state: String,
    pub hold_until: Option<i64>,
    pub list_cents: i64,
    pub promo: Option<String>,
    pub price_cents: i64,
    pub discount_cents: i64,
    pub addons_cents: i64,
    pub total_cents: i64,
    pub paid_cents: i64,
    pub refund_cents: i64,
}

pub(crate) const SEAT_COLS: &str = "id, run_id, dependent, guardian, state, hold_until, \
    list_cents, promo, price_cents, discount_cents, addons_cents, total_cents, paid_cents, \
    refund_cents";

impl FromRow for Seat {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            run: r.get(1)?,
            dependent: r.get(2)?,
            guardian: r.get(3)?,
            state: r.get(4)?,
            hold_until: r.get(5)?,
            list_cents: r.get(6)?,
            promo: r.get(7)?,
            price_cents: r.get(8)?,
            discount_cents: r.get(9)?,
            addons_cents: r.get(10)?,
            total_cents: r.get(11)?,
            paid_cents: r.get(12)?,
            refund_cents: r.get(13)?,
        })
    }
}

/// Carry a plugin error out of a store closure (rolls the transaction back).
pub(crate) fn store(e: Error) -> lilith_store::Error {
    match e {
        Error::Store(s) => s,
        e => lilith_store::Error::Refused(e.to_string()),
    }
}

/// Keep a plugin refusal as a value (commit what ran) but let a store error roll back.
pub(crate) fn split<T>(r: Result<T>) -> lilith_store::Result<Result<T>> {
    match r {
        Err(Error::Store(e)) => Err(e),
        r => Ok(r),
    }
}
