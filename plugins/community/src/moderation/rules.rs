//! Hold-for-review rules, read live from `community_settings` and applied at post
//! time: a new account (younger than N days), a link, or more than N mentions holds
//! the comment (status `held`). Moderators are exempt. The same gate refuses banned
//! authors and marks (and slows) posts by shadow-limited ones.

use lilith_skin::render::Mark;
use lilith_store::{params, Conn};

use super::sanction::{in_force, Kind};
use crate::comments::{Body, Comments, Error, Result};

/// Accounts younger than this many days are held by default.
pub const DEFAULT_NEW_DAYS: u32 = 3;
/// More mentions than this holds by default.
pub const DEFAULT_MENTIONS: u32 = 5;
const DAY_MS: i64 = 86_400_000;

const NEW_DAYS: &str = "mod.hold_new_days";
const LINKS: &str = "mod.hold_links";
const MENTIONS: &str = "mod.hold_mentions";

/// The live hold rules. `new_days` 0 = off; `max_mentions` 20 = effectively off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldRules {
    pub new_days: u32,
    pub links: bool,
    pub max_mentions: u32,
}

fn get(c: &Conn<'_>, key: &str) -> Result<Option<i64>> {
    let v: Option<(String,)> = c.opt(
        "SELECT value FROM community_settings WHERE key = ?1",
        params![key],
    )?;
    Ok(v.and_then(|(s,)| s.parse().ok()))
}

fn rules_in(c: &Conn<'_>) -> Result<HoldRules> {
    let n = |v: Option<i64>, max: u32, d: u32| {
        v.and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v <= max)
            .unwrap_or(d)
    };
    Ok(HoldRules {
        new_days: n(get(c, NEW_DAYS)?, 365, DEFAULT_NEW_DAYS),
        links: get(c, LINKS)?.is_none_or(|v| v != 0),
        max_mentions: n(get(c, MENTIONS)?, 20, DEFAULT_MENTIONS),
    })
}

fn has_link(b: &Body) -> bool {
    b.0.iter().any(|s| {
        let t = s.text.to_ascii_lowercase();
        s.marks.iter().any(|m| matches!(m, Mark::Link { .. }))
            || ["http://", "https://", "www."]
                .iter()
                .any(|p| t.contains(p))
    })
}

impl Comments {
    /// The live hold rules.
    pub fn hold_rules(&self) -> Result<HoldRules> {
        self.read(rules_in)
    }

    /// Set the hold rules (admin; the host checks the permission). Upserts only.
    pub fn set_hold_rules(&self, r: HoldRules) -> Result<()> {
        if r.new_days > 365 || r.max_mentions > 20 {
            return Err(Error::Bad("hold rule out of range"));
        }
        let kv = [
            (NEW_DAYS, i64::from(r.new_days)),
            (LINKS, i64::from(r.links)),
            (MENTIONS, i64::from(r.max_mentions)),
        ];
        self.write(|c| {
            for (k, v) in kv {
                c.execute(
                    "INSERT INTO community_settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                    params![k, v.to_string()],
                )?;
            }
            Ok(())
        })
    }

    /// Post-time gate inside the insert transaction: (status, shadow) for the new row.
    /// Without moderation wired every post is visible.
    pub(crate) fn gate(
        &self,
        c: &Conn<'_>,
        author: &str,
        body: &Body,
        mentions: usize,
    ) -> Result<(&'static str, bool)> {
        let Some(m) = self.moderation.as_deref() else {
            return Ok(("visible", false));
        };
        let now = self.now();
        if in_force(c, author, Kind::Ban, now)? {
            return Err(Error::Banned);
        }
        let shadow = in_force(c, author, Kind::Shadow, now)?;
        if shadow && !m.shadow.admit(author) {
            return Err(Error::RateLimited);
        }
        if self.can_moderate(author) {
            return Ok(("visible", shadow));
        }
        let r = rules_in(c)?;
        let young = r.new_days > 0
            && (m.ports.joined_at)(author).is_none_or(|j| now - j < i64::from(r.new_days) * DAY_MS);
        let held = young
            || (r.links && has_link(body))
            || mentions > usize::try_from(r.max_mentions).unwrap_or(usize::MAX);
        Ok((if held { "held" } else { "visible" }, shadow))
    }
}
