//! The visitor's skin override: `{skin, mode}`, each `None` = follow the admin default.
//! Signed-in users keep it server-side (additive `skin_choices`, revisions, insert only);
//! everyone gets the `li_skin` cookie (`<skin|->.<mode|->`), so a signed-out choice shows
//! from the first byte and merges into the account at the first signed-in request.
//! The `/skin/choice` route is `crate::skin::route`.

use lilith_store::migrate::{Error as MigrateError, Migration};
use lilith_store::{Conn, Result};
use serde::{Deserialize, Serialize};

use super::{known, Mode};

/// Cookie mirroring the choice (signed-out visitors, and the merge at sign-in).
pub const COOKIE: &str = "li_skin";

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS skin_choices (
    user TEXT NOT NULL,
    rev INTEGER NOT NULL,
    skin TEXT,
    mode TEXT,
    saved_ms INTEGER NOT NULL,
    PRIMARY KEY (user, rev)
);";

/// Additive: per-user skin choices as revisions (the newest row per user is live).
pub fn migration() -> std::result::Result<Migration, MigrateError> {
    Migration::new("lilithd-skin", 1, SCHEMA)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub skin: Option<String>,
    pub mode: Option<Mode>,
}

impl Choice {
    /// Only embedded pack ids survive; anything else follows the default.
    fn clean(mut self) -> Self {
        self.skin = self.skin.filter(|s| known(s));
        self
    }

    pub fn cookie_value(&self) -> String {
        let s = self.skin.as_deref().unwrap_or("-");
        format!("{s}.{}", self.mode.map_or("-", Mode::as_str))
    }

    /// Parse a `li_skin` value strictly; junk is `None`.
    pub fn from_cookie(v: &str) -> Option<Self> {
        let (s, m) = v.split_once('.')?;
        let skin = (s != "-").then(|| s.to_string());
        let mode = if m == "-" {
            None
        } else {
            Some(Mode::parse(m)?)
        };
        (skin.as_deref().is_none_or(known)).then_some(Self { skin, mode })
    }

    /// The `li_skin` choice in a `Cookie` header, if any.
    pub fn from_header(cookie: &str) -> Option<Self> {
        let v = cookie
            .split(';')
            .filter_map(|kv| kv.trim().split_once('='))
            .find(|(k, _)| *k == COOKIE)?;
        Self::from_cookie(v.1)
    }
}

/// The newest stored choice of `user`.
pub fn latest(c: &Conn<'_>, user: &str) -> Result<Option<Choice>> {
    let row: Option<(Option<String>, Option<String>)> = c.opt(
        "SELECT skin, mode FROM skin_choices WHERE user = ?1 ORDER BY rev DESC LIMIT 1",
        [user],
    )?;
    Ok(row.map(|(skin, mode)| {
        let mode = mode.as_deref().and_then(Mode::parse);
        Choice { skin, mode }.clean()
    }))
}

/// Save `choice` as the next revision for `user`.
pub fn insert(c: &Conn<'_>, user: &str, choice: &Choice) -> Result<()> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let mode = choice.mode.map(Mode::as_str);
    c.execute(
        "INSERT INTO skin_choices (user, rev, skin, mode, saved_ms) VALUES (?1,
         (SELECT COALESCE(MAX(rev), 0) + 1 FROM skin_choices WHERE user = ?1), ?2, ?3, ?4)",
        (user, choice.skin.as_deref(), mode, now),
    )?;
    Ok(())
}
