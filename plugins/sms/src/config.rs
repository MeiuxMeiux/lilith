//! Settings, read live by the host (settings.schema.json). Integers only: time is
//! minutes and milliseconds, money is micro-dollars.

const DAY_MIN: i64 = 1440;
const MIN_MS: u64 = 60_000;

/// One snapshot of the plugin settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Instance name in resource labels `lilith:<instance>:<purpose>`.
    pub instance: String,
    /// The pinned provider account id; empty = not set up (no provider handle).
    pub account: String,
    /// Local time offset from UTC in minutes (the settings tz).
    pub tz_offset_min: i32,
    /// Quiet window [start, end) in minutes of the local day; wraps midnight when
    /// start > end; start == end means no quiet hours.
    pub quiet_start_min: u16,
    pub quiet_end_min: u16,
    /// Messages per local day (sent or in flight).
    pub day_cap: u32,
    /// Reserved on the ledger per message (default: prices.toml `sms.segment`).
    pub price_micros: u64,
}

/// Price key in the one table (lilith-ledger prices.toml).
pub const PRICE_KEY: &str = "sms.segment";

/// Micro-dollars per segment from the compiled-in price table.
pub fn segment_price() -> u64 {
    lilith_ledger::prices::Prices::builtin()
        .unit(PRICE_KEY)
        .unwrap_or(u64::MAX)
}

impl Default for Config {
    fn default() -> Self {
        Self {
            instance: "nocturne".into(),
            account: String::new(),
            tz_offset_min: 0,
            quiet_start_min: 21 * 60,
            quiet_end_min: 8 * 60,
            day_cap: 100,
            price_micros: segment_price(),
        }
    }
}

impl Config {
    /// Minutes since the Unix epoch in local time.
    fn local_min(&self, now_ms: u64) -> i64 {
        let utc = i64::try_from(now_ms / MIN_MS).unwrap_or(i64::MAX / 2);
        utc + i64::from(self.tz_offset_min)
    }

    /// Local day number (the day cap window).
    pub fn local_day(&self, now_ms: u64) -> i64 {
        self.local_min(now_ms).div_euclid(DAY_MIN)
    }

    /// True inside the quiet window.
    pub fn quiet(&self, now_ms: u64) -> bool {
        let m = self.local_min(now_ms).rem_euclid(DAY_MIN);
        let (s, e) = (
            i64::from(self.quiet_start_min) % DAY_MIN,
            i64::from(self.quiet_end_min) % DAY_MIN,
        );
        match s.cmp(&e) {
            std::cmp::Ordering::Equal => false,
            std::cmp::Ordering::Less => s <= m && m < e,
            std::cmp::Ordering::Greater => m >= s || m < e,
        }
    }
}
