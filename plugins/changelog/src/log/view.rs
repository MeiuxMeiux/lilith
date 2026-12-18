//! The read model every output starts from: releases newest first, entries with
//! overrides applied, superseded and hidden entries left out, empty releases dropped.

use rusqlite::Row;
use serde::Serialize;

use super::{Changelog, Result};
use crate::conv::Kind;

/// One visible entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntryView {
    pub id: String,
    #[serde(serialize_with = "kind_str")]
    pub kind: Kind,
    pub scope: String,
    /// The override text when one is set, else the generated text.
    pub text: String,
    pub cards: Vec<String>,
    pub edited: bool,
    #[serde(skip)]
    release: String,
}

fn kind_str<S: serde::Serializer>(k: &Kind, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(k.as_str())
}

/// One release with its visible entries in section order, then log order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseView {
    pub version: String,
    pub date: String,
    pub published: bool,
    pub entries: Vec<EntryView>,
}

impl lilith_store::FromRow for EntryView {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = r.get(1)?;
        let cards: String = r.get(4)?;
        let over: Option<String> = r.get(5)?;
        Ok(Self {
            id: r.get(0)?,
            // CHECK constraint keeps kind in the set; Feat is a safe fallback.
            kind: Kind::parse(&kind).unwrap_or(Kind::Feat),
            scope: r.get(2)?,
            edited: over.is_some(),
            text: over.unwrap_or(r.get(3)?),
            cards: cards
                .split(',')
                .filter(|c| !c.is_empty())
                .map(Into::into)
                .collect(),
            release: r.get(6)?,
        })
    }
}

impl Changelog {
    /// Visible releases, newest first. `published_only` is the public gate.
    pub fn releases(&self, published_only: bool) -> Result<Vec<ReleaseView>> {
        let (rels, entries) = self.read(|c| {
            let rels: Vec<(String, String, Option<i64>)> = c.all(
                "SELECT version, date, published_at FROM changelog_releases
                 ORDER BY sort_key DESC",
                [],
            )?;
            let entries: Vec<EntryView> = c.all(
                "SELECT e.id, e.kind, e.scope, e.text, e.cards, o.text, e.release
                 FROM changelog_entries e
                 LEFT JOIN changelog_overrides o ON o.entry_id = e.id
                 WHERE e.superseded = 0 AND COALESCE(o.hidden, 0) = 0
                 ORDER BY e.seq",
                [],
            )?;
            Ok((rels, entries))
        })?;
        let mut out = Vec::new();
        for (version, date, at) in rels {
            if published_only && at.is_none() {
                continue;
            }
            let mut mine: Vec<EntryView> = entries
                .iter()
                .filter(|e| e.release == version)
                .cloned()
                .collect();
            mine.sort_by_key(|e| e.kind);
            if !mine.is_empty() {
                out.push(ReleaseView {
                    version,
                    date,
                    published: at.is_some(),
                    entries: mine,
                });
            }
        }
        Ok(out)
    }
}
