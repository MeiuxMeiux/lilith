//! Regeneration: parsed log -> upserted releases and entries. Never deletes; an
//! unpublished entry the new log no longer yields is marked superseded (and comes
//! back if a later log yields it again). Published releases and their entries are
//! left exactly as they are. Overrides are never read or written here.

use lilith_store::params;

use super::{Changelog, Result};
use crate::parse::parse;
use crate::release::group;

const PUBLISHED: &str = "SELECT version FROM changelog_releases WHERE published_at IS NOT NULL";

/// What one regeneration did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Regen {
    pub releases: usize,
    pub entries: usize,
    pub superseded: usize,
}

impl Changelog {
    /// Regenerate from `git log` text (format in [`crate::parse`]).
    pub fn regenerate(&self, log: &str) -> Result<Regen> {
        let releases = group(&parse(log)?);
        let now = (self.clock)();
        self.write(|c| {
            let (gen,): (i64,) = c.one(
                "SELECT COALESCE(MAX(gen), 0) + 1 FROM changelog_entries",
                [],
            )?;
            let mut out = Regen::default();
            let mut seq = 0i64;
            for r in &releases {
                out.releases += c.execute(
                    "INSERT INTO changelog_releases (version, sort_key, date, updated_at)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (version) DO UPDATE SET sort_key = excluded.sort_key,
                       date = excluded.date, updated_at = excluded.updated_at
                     WHERE published_at IS NULL
                       AND (sort_key != excluded.sort_key OR date != excluded.date)",
                    params![r.version, r.sort_key, r.date, now],
                )?;
                let (frozen,): (i64,) = c.one(
                    "SELECT COUNT(*) FROM changelog_releases
                     WHERE version = ?1 AND published_at IS NOT NULL",
                    params![r.version],
                )?;
                for d in r.drafts.iter().filter(|_| frozen == 0) {
                    seq += 1;
                    let sql = format!(
                        "INSERT INTO changelog_entries
                         (id, release, kind, scope, text, cards, seq, gen, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                         ON CONFLICT (id) DO UPDATE SET release = excluded.release,
                           kind = excluded.kind, scope = excluded.scope,
                           text = excluded.text, cards = excluded.cards,
                           seq = excluded.seq, gen = excluded.gen, superseded = 0,
                           updated_at = excluded.updated_at
                         WHERE changelog_entries.release NOT IN ({PUBLISHED})"
                    );
                    out.entries += c.execute(
                        &sql,
                        params![
                            d.id,
                            r.version,
                            d.kind.as_str(),
                            d.scope,
                            d.text,
                            d.cards.join(","),
                            seq,
                            gen,
                            now
                        ],
                    )?;
                }
            }
            let sql = format!(
                "UPDATE changelog_entries SET superseded = 1, updated_at = ?2
                 WHERE gen != ?1 AND superseded = 0 AND release NOT IN ({PUBLISHED})"
            );
            out.superseded = c.execute(&sql, params![gen, now])?;
            Ok(out)
        })
    }
}
