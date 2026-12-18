//! Update mode (DOGFOOD-06): [`Portable::update`] imports as usual, then turns each
//! `Changed` conflict into a NEW revision of that node (append-only, author `import`:
//! no row is updated or deleted). A node whose latest revision was written by anyone
//! but `import` (an admin or agent edit since the import) is held, as is a change that
//! is not in the body (title, settings, status: those are never overwritten).

use std::collections::BTreeMap;
use std::path::Path;

use lilith_store::params;
use serde_json::Value;

use super::walk::walk;
use super::{sanitize, Doc, PortError, Portable, Reason, Report};
use crate::revisions::MAX_BODY;

/// The revision author that marks a body as written by an import.
pub const IMPORT_AUTHOR: &str = "import";

/// Why a changed page was not revised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hold {
    /// The latest revision is by someone else (`author`): edited since the import.
    EditedSinceImport { author: String },
    /// Only the title, settings or status differ; those are never overwritten.
    NotInBody,
    /// The new body is over [`MAX_BODY`].
    TooLarge,
}

/// One changed page left as is, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub path: String,
    pub hold: Hold,
}

/// What an update did: `report.conflicts` keeps only the conflicts not revised.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Updated {
    pub report: Report,
    /// Paths that got a new revision.
    pub revised: Vec<String>,
    pub held: Vec<Held>,
}

impl Portable {
    /// [`Portable::import`] `folder`, then append a revision for each changed page that
    /// only the import ever wrote; everything else is held and named.
    pub fn update(&self, folder: &Path) -> Result<Updated, PortError> {
        let report = self.import(folder)?;
        let mut docs: BTreeMap<String, Doc> = BTreeMap::new();
        for f in walk(folder)?.0 {
            if let Ok(d) = self.validate(&f) {
                docs.insert(d.path(), d);
            }
        }
        let mut out = Updated::default();
        let (changed, rest): (Vec<_>, Vec<_>) =
            (report.conflicts.iter().cloned()).partition(|c| c.reason == Reason::Changed);
        out.report = Report {
            conflicts: rest,
            ..report
        };
        for c in changed {
            let Some(d) = docs.get(&c.path) else {
                out.report.conflicts.push(c);
                continue;
            };
            match self.revise(d)? {
                None => out.revised.push(c.path),
                Some(hold) => {
                    out.held.push(Held {
                        path: c.path.clone(),
                        hold,
                    });
                    out.report.conflicts.push(c);
                }
            }
        }
        Ok(out)
    }

    /// Append `d`'s body as a new revision of node `d.id`, or say why not (one write).
    fn revise(&self, d: &Doc) -> Result<Option<Hold>, PortError> {
        let (now, cfg) = ((self.clock)(), self.cfg.clone());
        let mut hold = None;
        self.store.write(|c| {
            let sql = "SELECT rev, author, body FROM content_revisions WHERE node_id = ?1
                       ORDER BY rev DESC LIMIT 1";
            let last: Option<(i64, String, String)> = c.opt(sql, params![d.id])?;
            let (rev, author, old) = last.unwrap_or((0, IMPORT_AUTHOR.into(), "[]".into()));
            let old: Vec<Value> = serde_json::from_str(&old).unwrap_or_default();
            let body = serde_json::to_string(&d.body).unwrap_or_else(|_| "[]".into());
            hold = if author != IMPORT_AUTHOR {
                Some(Hold::EditedSinceImport { author })
            } else if sanitize::clean(&old, &cfg) == d.body {
                Some(Hold::NotInBody)
            } else if body.len() > MAX_BODY {
                Some(Hold::TooLarge)
            } else {
                None
            };
            if hold.is_none() {
                c.execute(
                    "INSERT INTO content_revisions (node_id, rev, body, author, restored_from,
                     created_at) VALUES (?1, ?2, ?3, ?4, NULL, ?5)",
                    params![d.id, rev + 1, body, IMPORT_AUTHOR, now],
                )?;
            }
            Ok(())
        })?;
        Ok(hold)
    }
}
