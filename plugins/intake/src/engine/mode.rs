//! Booking modes (BK-02): the eight shapes a client's booking can take. A preset picks
//! one; the mode decides which rules are required and which engine module serves it.

use serde::{Deserialize, Serialize};

/// How a booking is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Ask for a date; the owner holds, accepts or declines (a DJ, a speaker).
    Request,
    /// Fixed runs with a seat count and a waitlist (the runs plugin serves it).
    Seats,
    /// The whole vehicle or venue by the hour, with a minimum and gratuity.
    Charter,
    /// Timed appointment slots from a weekly pattern.
    Slots,
    /// Several days or nights: rentals, stays.
    MultiDay,
    /// A repeating series (a weekly class).
    Recurring,
    /// One booking for a party of several people.
    Group,
}

impl Mode {
    pub const ALL: [Mode; 7] = [
        Mode::Request,
        Mode::Seats,
        Mode::Charter,
        Mode::Slots,
        Mode::MultiDay,
        Mode::Recurring,
        Mode::Group,
    ];

    /// Rule keys this mode cannot work without.
    pub fn needs(self) -> &'static [&'static str] {
        match self {
            Mode::Request => &[],
            Mode::Seats => &["capacity"],
            Mode::Charter => &["rate_cents_per_hour", "min_hours", "capacity"],
            Mode::Slots => &["slot_minutes"],
            Mode::MultiDay => &["checkin", "checkout", "rate_cents_per_night"],
            Mode::Recurring => &["slot_minutes", "max_occurrences"],
            Mode::Group => &["min_party", "max_party"],
        }
    }

    /// Does the booking hold a date span exclusively (overlap refused)?
    pub fn exclusive(self) -> bool {
        !matches!(self, Mode::Seats | Mode::Group)
    }
}

/// Deposit policy: off by default; a share in basis points when on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Deposit {
    #[default]
    Off,
    /// The customer may pay a deposit now or everything later.
    Optional,
    /// No booking without the deposit.
    Required,
}
