//! Hourly price card (`quote_card` block): a rate, a minimum, a cap and a gratuity. The server
//! markup is the whole card as text (rate, terms, the minimum-hours line); the `quote` island
//! adds a custom slider that re-prices live. Integer cents only. No native controls, no style.
use serde::{Deserialize, Serialize};

use super::url::esc;

/// Longest title / note, in chars.
pub const QUOTE_TITLE_MAX: usize = 300;
pub const QUOTE_NOTE_MAX: usize = 500;
const RATE_MAX: i64 = 10_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct QuoteCard {
    #[serde(default)]
    pub title: Option<String>,
    pub rate_cents: i64,
    pub min_hours: u32,
    pub max_hours: u32,
    pub gratuity_bps: u32,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// `cents * bps / 10000`, rounded half to even (the rule of `lilith-pricing`'s `round::bps_of`).
pub fn bps_of(cents: i64, bps: u32) -> i64 {
    let (n, d) = (i128::from(cents) * i128::from(bps), 10_000i128);
    let (q, r) = (n.div_euclid(d), n.rem_euclid(d));
    let up = 2 * r > d || (2 * r == d && q % 2 != 0);
    i64::try_from(q + i128::from(up)).unwrap_or(i64::MAX)
}

/// `(subtotal, gratuity, total)` in cents for `hours` at `rate` cents an hour.
pub fn price(rate: i64, hours: u32, bps: u32) -> (i64, i64, i64) {
    let sub = rate.saturating_mul(i64::from(hours));
    let tip = bps_of(sub, bps);
    (sub, tip, sub + tip)
}

/// Cents as dollars with thousands commas: 15000 -> `$150`, 15050 -> `$150.50`.
pub fn money(c: i64) -> String {
    let d = (c / 100).to_string();
    let mut g = String::new();
    for (i, ch) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            g.push(',');
        }
        g.push(ch);
    }
    match c % 100 {
        0 => format!("${g}"),
        r => format!("${g}.{r:02}"),
    }
}

fn pct(bps: u32) -> String {
    match bps % 100 {
        0 => format!("{}%", bps / 100),
        r if r % 10 == 0 => format!("{}.{}%", bps / 100, r / 10),
        r => format!("{}.{r:02}%", bps / 100),
    }
}

fn hours(n: u32) -> String {
    format!("{n} hour{}", if n == 1 { "" } else { "s" })
}

impl QuoteCard {
    /// Rate, hours and gratuity in range; title and note short; the unit is `hour` or absent.
    pub fn ok(&self) -> bool {
        let short = |s: &Option<String>, n| s.as_ref().is_none_or(|s| s.chars().count() <= n);
        (1..=RATE_MAX).contains(&self.rate_cents)
            && 1 <= self.min_hours
            && self.min_hours <= self.max_hours
            && self.max_hours <= 24
            && self.gratuity_bps <= 10_000
            && self.unit.as_deref().is_none_or(|u| u == "hour")
            && short(&self.title, QUOTE_TITLE_MAX)
            && short(&self.note, QUOTE_NOTE_MAX)
    }

    /// The summary line for `h` hours: `4 hours: $600 + $120 gratuity = $720`.
    pub fn line(&self, h: u32) -> String {
        let (s, t, all) = price(self.rate_cents, h, self.gratuity_bps);
        format!(
            "{}: {} + {} gratuity = {}",
            hours(h),
            money(s),
            money(t),
            money(all)
        )
    }

    /// The card (escaped); a bad block renders nothing (the caller placeholders).
    pub fn html(&self) -> String {
        if !self.ok() {
            return String::new();
        }
        let mut h = format!(
            "<section class=\"li-quote\" data-island=\"quote\" data-rate=\"{}\" data-min=\"{}\" data-max=\"{}\" data-bps=\"{}\">",
            self.rate_cents, self.min_hours, self.max_hours, self.gratuity_bps
        );
        if let Some(t) = self.title.as_deref().filter(|t| !t.trim().is_empty()) {
            h += &format!("<h2>{}</h2>", esc(t));
        }
        h += &format!(
            "<p class=\"li-quote-rate\"><strong>{}</strong> an hour</p>",
            esc(&money(self.rate_cents))
        );
        h += &format!(
            "<ul class=\"li-quote-terms\"><li>{}-hour minimum</li><li>plus {} gratuity</li><li>Up to {}</li></ul>",
            self.min_hours,
            pct(self.gratuity_bps),
            hours(self.max_hours)
        );
        h += &format!(
            "<p class=\"li-quote-line\" data-quote-line>{}</p>",
            esc(&self.line(self.min_hours))
        );
        if let Some(n) = self.note.as_deref().filter(|n| !n.trim().is_empty()) {
            h += &format!("<p class=\"li-quote-note\">{}</p>", esc(n));
        }
        h + "</section>"
    }
}
