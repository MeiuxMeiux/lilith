//! Staff tags on a guardian or kid profile: lowercase words (`a-z0-9`, space, dash; at most
//! 24 chars, 20 per profile). Replacing the set is one access-log change.

use lilith_store::params;

use crate::access::{put, Kind};
use crate::model::{Error, Result};
use crate::timeline::{known, Subject};
use crate::Household;

pub const MAX_TAGS: usize = 20;

/// Normalize one tag (trim, lowercase, single spaces); None when it breaks the rule.
pub fn tag(t: &str) -> Option<String> {
    let t = t
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let mut cs = t.chars();
    let first = cs.next()?;
    let ok = (first.is_ascii_lowercase() || first.is_ascii_digit())
        && t.len() <= 24
        && cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == ' ' || c == '-');
    ok.then_some(t)
}

impl Household {
    /// Replace the profile's tags; returns the stored set, sorted.
    pub fn set_tags(&self, actor: &str, s: &Subject, tags: &[String]) -> Result<Vec<String>> {
        let mut set = Vec::new();
        for t in tags {
            let t = tag(t).ok_or(Error::Invalid("tags"))?;
            if !set.contains(&t) {
                set.push(t);
            }
        }
        if set.len() > MAX_TAGS {
            return Err(Error::Invalid("tags"));
        }
        set.sort();
        let now = self.now();
        self.db.write(|c| {
            Ok(known(c, s).and_then(|()| {
                c.execute(
                    "DELETE FROM household_tags WHERE subject_kind = ?1 AND subject = ?2",
                    params![s.word(), s.id],
                )?;
                for t in &set {
                    c.execute(
                        "INSERT INTO household_tags (subject_kind, subject, tag, at) \
                         VALUES (?1, ?2, ?3, ?4)",
                        params![s.word(), s.id, t, now],
                    )?;
                }
                put(
                    c,
                    now,
                    actor,
                    &s.id,
                    "tags.set",
                    Kind::Change,
                    &set.join(","),
                )?;
                Ok(())
            }))
        })??;
        Ok(set)
    }

    /// The profile's tags, sorted.
    pub fn tags(&self, s: &Subject) -> Result<Vec<String>> {
        Ok(self.db.read(|c| {
            c.all::<(String,)>(
                "SELECT tag FROM household_tags WHERE subject_kind = ?1 AND subject = ?2 ORDER BY tag",
                params![s.word(), s.id],
            )
        })?
        .into_iter()
        .map(|(t,)| t)
        .collect())
    }

    /// Every tag in use (the picker's options), most used first, at most 100.
    pub fn tag_options(&self) -> Result<Vec<String>> {
        Ok(self
            .db
            .read(|c| {
                c.all::<(String,)>(
                "SELECT tag FROM household_tags GROUP BY tag ORDER BY COUNT(*) DESC, tag LIMIT 100",
                params![],
            )
            })?
            .into_iter()
            .map(|(t,)| t)
            .collect())
    }
}
