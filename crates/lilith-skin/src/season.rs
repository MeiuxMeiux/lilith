//! Seasons: a date-windowed overlay of a few colour tokens on the active skin. The host
//! passes today's UTC date in (never read here), serves [`season_css`] as a hashed static
//! asset, and hands the renderer a [`SeasonLink`]; no inline `<style>`.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use crate::render::SeasonLink;
pub use crate::season_css::{check_aa, season_css, skin_variants, SeasonError, Tokens};

/// At most this many seasons per site.
pub const SEASONS_MAX: usize = 12;
/// Banner text cap, in chars.
pub const SEASON_BANNER_MAX: usize = 80;
/// The closed set of colour tokens a season may override (each variant).
pub const SEASON_TOKENS: &[&str] = &["accent", "on-accent", "accent-text", "scrim"];

/// A calendar day; Feb 29 is allowed (it simply never matches in a common year).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MonthDay {
    pub month: u8,
    pub day: u8,
}

impl MonthDay {
    pub const fn new(month: u8, day: u8) -> Self {
        Self { month, day }
    }
    pub fn valid(self) -> bool {
        const LEN: [u8; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        (1..=12).contains(&self.month) && (1..=LEN[self.month as usize - 1]).contains(&self.day)
    }
    /// Every day of a leap calendar, Jan 1 to Dec 31.
    fn all() -> impl Iterator<Item = MonthDay> {
        (1..=12u8)
            .flat_map(|m| (1..=31u8).map(move |d| MonthDay::new(m, d)))
            .filter(|md| md.valid())
    }
}

/// Token overrides for one variant: token name (no `--li-`) -> `#rrggbb`.
pub type Overrides = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Season {
    pub id: String,
    pub name: String,
    /// Inclusive window; `end < start` wraps the year (Dec 20 .. Jan 5).
    pub start: MonthDay,
    pub end: MonthDay,
    pub dark: Overrides,
    pub light: Overrides,
    pub banner: Option<String>,
}

impl Season {
    pub fn contains(&self, d: MonthDay) -> bool {
        if self.start <= self.end {
            self.start <= d && d <= self.end
        } else {
            d >= self.start || d <= self.end
        }
    }
}

pub(crate) fn slug(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

fn check_one(s: &Season) -> Result<(), SeasonError> {
    let id = || s.id.clone();
    if !slug(&s.id) {
        return Err(SeasonError::BadId(s.id.chars().take(40).collect()));
    }
    let n = s.name.trim().chars().count();
    if n == 0 || s.name.chars().count() > 80 {
        return Err(SeasonError::BadName(id()));
    }
    if !s.start.valid() || !s.end.valid() {
        return Err(SeasonError::BadDate(id()));
    }
    if s.banner
        .as_ref()
        .is_some_and(|b| b.chars().count() > SEASON_BANNER_MAX)
    {
        return Err(SeasonError::BannerTooLong(id()));
    }
    if !s.dark.keys().eq(s.light.keys()) {
        return Err(SeasonError::VariantMismatch(id()));
    }
    for (token, hex) in s.dark.iter().chain(&s.light) {
        if !SEASON_TOKENS.contains(&token.as_str()) {
            let token = token.chars().take(40).collect();
            return Err(SeasonError::UnknownToken { id: id(), token });
        }
        if crate::parse_hex(hex).is_none() {
            return Err(SeasonError::BadHex {
                id: id(),
                token: token.clone(),
            });
        }
    }
    Ok(())
}

/// Shape, cap, ids and overlap. AA against a skin is [`check_aa`].
pub fn validate(seasons: &[Season]) -> Result<(), SeasonError> {
    if seasons.len() > SEASONS_MAX {
        return Err(SeasonError::TooMany(seasons.len()));
    }
    for (i, s) in seasons.iter().enumerate() {
        check_one(s)?;
        if seasons[..i].iter().any(|o| o.id == s.id) {
            return Err(SeasonError::DupId(s.id.clone()));
        }
    }
    for d in MonthDay::all() {
        let mut on = seasons.iter().filter(|s| s.contains(d));
        if let (Some(a), Some(b)) = (on.next(), on.next()) {
            let (a, b) = (a.id.clone(), b.id.clone());
            return Err(SeasonError::Overlap {
                a,
                b,
                month: d.month,
                day: d.day,
            });
        }
    }
    Ok(())
}

/// The season whose window holds `today` (UTC, passed in), if any.
pub fn active(seasons: &[Season], today: MonthDay) -> Option<&Season> {
    seasons.iter().find(|s| s.contains(today))
}
