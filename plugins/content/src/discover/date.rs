//! Dates from epoch milliseconds, no time crate: RFC 3339 (Atom, JSON Feed, sitemap)
//! and RFC 822 (RSS), always UTC. Uses the days-to-civil algorithm (proleptic Gregorian).

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

struct Civil {
    y: i64,
    m: usize,
    d: i64,
    secs: i64,
    wday: usize,
}

fn civil(ms: i64) -> Civil {
    let secs_all = ms.div_euclid(1000);
    let days = secs_all.div_euclid(86_400);
    let secs = secs_all.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    Civil {
        y,
        m: usize::try_from(m).unwrap_or(1),
        d,
        secs,
        wday: usize::try_from((days + 4).rem_euclid(7)).unwrap_or(0),
    }
}

fn hms(s: i64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// `2026-11-19T03:53:00Z`.
pub fn rfc3339(ms: i64) -> String {
    let c = civil(ms);
    format!("{:04}-{:02}-{:02}T{}Z", c.y, c.m, c.d, hms(c.secs))
}

/// `Thu, 19 Nov 2026 03:53:00 +0000`.
pub fn rfc822(ms: i64) -> String {
    let c = civil(ms);
    let month = MONTHS.get(c.m.wrapping_sub(1)).copied().unwrap_or("Jan");
    let day = DAYS.get(c.wday).copied().unwrap_or("Sun");
    format!("{day}, {:02} {month} {:04} {} +0000", c.d, c.y, hms(c.secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc822(0), "Thu, 01 Jan 1970 00:00:00 +0000");
        // 2026-11-19T03:53:00Z
        let ms = 1_795_060_380_000;
        assert_eq!(rfc3339(ms), "2026-11-19T03:53:00Z");
        assert_eq!(rfc822(ms), "Thu, 19 Nov 2026 03:53:00 +0000");
        assert_eq!(rfc3339(951_782_400_000), "2000-02-29T00:00:00Z");
    }
}
