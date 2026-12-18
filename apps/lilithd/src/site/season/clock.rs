//! The season clock: today's UTC calendar day, pinnable per thread for tests.

use std::cell::Cell;
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_skin::MonthDay;

thread_local! {
    static FIXED: Cell<Option<MonthDay>> = const { Cell::new(None) };
}

/// Injectable clock: pin today's UTC date for requests served on this thread (tests run
/// on a current-thread runtime); `None` returns to the system clock.
#[doc(hidden)]
pub fn fix_today(d: Option<MonthDay>) {
    FIXED.with(|f| f.set(d));
}

/// Today's UTC calendar day.
pub fn today() -> MonthDay {
    FIXED.with(Cell::get).unwrap_or_else(|| {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
        month_day(ms)
    })
}

/// The UTC calendar day of a unix-ms instant (days-to-civil).
pub fn month_day(ms: i64) -> MonthDay {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    MonthDay::new(month as u8, day as u8)
}
