//! DS-24: flavor feedback from the gallery dock. Each save is a full snapshot row
//! `{skin, rating?, shortlist, pick, comment?}` for one visitor (signed in = `u:<id>`, else
//! the `li_fb` cookie id); the newest row per (visitor, skin) is live. Live rows with a
//! rating, a comment or "this one" are the admin's to-dos until marked done; a newer save
//! re-opens it. Insert only: `skin_feedback` and `skin_feedback_done` never update or delete.

use lilith_store::migrate::{Error as MigrateError, Migration};
use lilith_store::{Conn, Result};
use serde::{Deserialize, Serialize};

/// Cookie naming a signed-out visitor's feedback.
pub const COOKIE: &str = "li_fb";
/// Longest comment (chars); most rows one visitor may write.
pub const MAX_COMMENT: usize = 2000;
pub const MAX_ROWS: i64 = 200;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS skin_feedback (
    id INTEGER PRIMARY KEY,
    visitor TEXT NOT NULL,
    skin TEXT NOT NULL,
    rating INTEGER CHECK (rating BETWEEN 1 AND 5),
    shortlist INTEGER NOT NULL DEFAULT 0 CHECK (shortlist IN (0, 1)),
    pick INTEGER NOT NULL DEFAULT 0 CHECK (pick IN (0, 1)),
    comment TEXT CHECK (comment IS NULL OR length(comment) <= 2000),
    saved_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS skin_feedback_vs ON skin_feedback (visitor, skin, id);
CREATE TABLE IF NOT EXISTS skin_feedback_done (
    id INTEGER PRIMARY KEY REFERENCES skin_feedback (id),
    done_ms INTEGER NOT NULL
);";

/// Additive: the feedback rows and their done marks.
pub fn migration() -> std::result::Result<Migration, MigrateError> {
    Migration::new("lilithd-skin-feedback", 1, SCHEMA)
}

/// One save from the dock.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feedback {
    pub skin: String,
    #[serde(default)]
    pub rating: Option<u8>,
    #[serde(default)]
    pub shortlist: bool,
    #[serde(default)]
    pub pick: bool,
    #[serde(default)]
    pub comment: Option<String>,
}

impl Feedback {
    /// Known skin, rating 1..=5, comment within [`MAX_COMMENT`] (blank = none).
    pub fn clean(mut self) -> Option<Self> {
        self.comment = self
            .comment
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
        let ok = super::known(&self.skin)
            && self.rating.is_none_or(|r| (1..=5).contains(&r))
            && self
                .comment
                .as_deref()
                .is_none_or(|c| c.chars().count() <= MAX_COMMENT);
        ok.then_some(self)
    }
}

/// A live row as the admin sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    pub id: i64,
    pub visitor: String,
    #[serde(flatten)]
    pub feedback: Feedback,
    pub saved_ms: i64,
    pub done: bool,
}

fn now() -> i64 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    d.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Save `f` for `visitor`; `Ok(false)` when the visitor is over [`MAX_ROWS`].
pub fn insert(c: &Conn<'_>, visitor: &str, f: &Feedback) -> Result<bool> {
    let (n,): (i64,) = c.one(
        "SELECT COUNT(*) FROM skin_feedback WHERE visitor = ?1",
        [visitor],
    )?;
    if n >= MAX_ROWS {
        return Ok(false);
    }
    c.execute(
        "INSERT INTO skin_feedback (visitor, skin, rating, shortlist, pick, comment, saved_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        (
            visitor,
            &f.skin,
            f.rating,
            f.shortlist,
            f.pick,
            f.comment.as_deref(),
            now(),
        ),
    )?;
    Ok(true)
}

/// Live rows that carry a rating, a comment or a pick, newest first (at most `limit`).
pub fn todos(c: &Conn<'_>, limit: i64) -> Result<Vec<Todo>> {
    let rows: Vec<(String,)> = c.all(
        "SELECT json_object('id', f.id, 'visitor', f.visitor, 'saved_ms', f.saved_ms,
                'skin', f.skin, 'rating', f.rating,
                'shortlist', json(iif(f.shortlist, 'true', 'false')),
                'pick', json(iif(f.pick, 'true', 'false')), 'comment', f.comment,
                'done', json(iif(EXISTS (SELECT 1 FROM skin_feedback_done d WHERE d.id = f.id),
                                 'true', 'false')))
         FROM skin_feedback f
         WHERE f.id = (SELECT MAX(id) FROM skin_feedback g
                       WHERE g.visitor = f.visitor AND g.skin = f.skin)
           AND (f.rating IS NOT NULL OR f.comment IS NOT NULL OR f.pick = 1)
         ORDER BY f.id DESC LIMIT ?1",
        [limit],
    )?;
    let todo = |(j,): (String,)| serde_json::from_str(&j).ok();
    Ok(rows.into_iter().filter_map(todo).collect())
}

/// Mark row `id` done (idempotent); `Ok(false)` when no such row.
pub fn done(c: &Conn<'_>, id: i64) -> Result<bool> {
    let (n,): (i64,) = c.one("SELECT COUNT(*) FROM skin_feedback WHERE id = ?1", [id])?;
    if n == 0 {
        return Ok(false);
    }
    c.execute(
        "INSERT OR IGNORE INTO skin_feedback_done (id, done_ms) VALUES (?1, ?2)",
        (id, now()),
    )?;
    Ok(true)
}
