//! Preset rules (BK-02): every knob a booking preset can set, all optional so a product
//! file overrides only what differs. Money is integer cents, shares are basis points.

use serde::{Deserialize, Serialize};

use super::mode::Deposit;

macro_rules! rules {
    ($($f:ident: $t:ty),* $(,)?) => {
        /// The knobs. `None` = not set here (the preset's value, or the mode's default).
        #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct Rules { $(pub $f: Option<$t>,)* }

        impl Rules {
            /// `over` wins field by field.
            pub fn merge(&self, over: &Rules) -> Rules {
                Rules { $($f: over.$f.clone().or_else(|| self.$f.clone()),)* }
            }
            /// The raw value of `key` as text, if set.
            pub fn raw(&self, key: &str) -> Option<String> {
                match key {
                    $(stringify!($f) => self.$f.as_ref().map(|v| show(v)),)*
                    _ => None,
                }
            }
            /// Every key a rules table may carry.
            pub const KEYS: &'static [&'static str] = &[$(stringify!($f)),*];
        }
    };
}

trait Show {
    fn text(&self) -> String;
}
impl Show for u32 {
    fn text(&self) -> String {
        self.to_string()
    }
}
impl Show for i64 {
    fn text(&self) -> String {
        self.to_string()
    }
}
impl Show for bool {
    fn text(&self) -> String {
        self.to_string()
    }
}
impl Show for String {
    fn text(&self) -> String {
        self.clone()
    }
}
impl Show for Deposit {
    fn text(&self) -> String {
        format!("{self:?}").to_lowercase()
    }
}
impl Show for Vec<u32> {
    fn text(&self) -> String {
        let v: Vec<String> = self.iter().map(u32::to_string).collect();
        v.join(" and ")
    }
}
fn show<T: Show>(v: &T) -> String {
    v.text()
}

rules! {
    zone: String,
    capacity: u32,
    rate_cents_per_hour: i64,
    rate_cents_per_night: i64,
    min_hours: u32,
    gratuity_bp: u32,
    deposit: Deposit,
    deposit_bp: u32,
    hold_minutes: u32,
    slot_minutes: u32,
    buffer_minutes: u32,
    lead_hours: u32,
    horizon_months: u32,
    max_per_day: u32,
    checkin: String,
    checkout: String,
    max_occurrences: u32,
    min_party: u32,
    max_party: u32,
    waitlist: bool,
    undo_minutes: u32,
    remind_hours: Vec<u32>,
}

/// Keys that still mean the same thing after switching to another preset.
pub const CARRY: [&str; 7] = [
    "zone",
    "lead_hours",
    "horizon_months",
    "hold_minutes",
    "undo_minutes",
    "remind_hours",
    "capacity",
];

impl Rules {
    /// `key` as a person reads it: cents as dollars, basis points as a percent.
    pub fn human(&self, key: &str) -> Option<String> {
        let raw = self.raw(key)?;
        if key.contains("cents") {
            let c: i64 = raw.parse().ok()?;
            return Some(if c % 100 == 0 {
                format!("${}", c / 100)
            } else {
                format!("${}.{:02}", c / 100, c % 100)
            });
        }
        if key.ends_with("_bp") {
            let b: u32 = raw.parse().ok()?;
            return Some(if b.is_multiple_of(100) {
                format!("{}%", b / 100)
            } else {
                format!("{}.{:02}%", b / 100, b % 100)
            });
        }
        Some(raw)
    }

    /// Only the [`CARRY`] keys of `self`.
    pub fn carried(&self) -> Rules {
        let mut r = Rules::default();
        r.zone.clone_from(&self.zone);
        r.lead_hours = self.lead_hours;
        r.horizon_months = self.horizon_months;
        r.hold_minutes = self.hold_minutes;
        r.undo_minutes = self.undo_minutes;
        r.remind_hours.clone_from(&self.remind_hours);
        r.capacity = self.capacity;
        r
    }
}
