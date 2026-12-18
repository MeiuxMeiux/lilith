//! The merge write: one transaction, parents first, INSERT only (never UPDATE).

use std::collections::BTreeMap;

use lilith_store::{params, Conn};

use super::doc::{hash, media, Doc};
use super::load::load_all;
use super::{sanitize, Conflict, PortError, Portable, Reason, Refused, Report};
use crate::revisions::MAX_BODY;

impl Portable {
    /// Apply sorted, validated documents; existing rows are only read.
    pub(super) fn merge(&self, docs: Vec<Doc>, report: &mut Report) -> Result<(), PortError> {
        let now = (self.clock)();
        let cfg = self.cfg.clone();
        self.store.write(|c| {
            let mut have = load_all(c).map_err(|e| lilith_store::Error::Refused(e.to_string()))?;
            for d in have.values_mut() {
                d.body = sanitize::clean(&d.body, &cfg);
                d.media = media(&d.body);
            }
            let mut paths: BTreeMap<String, String> = have
                .values()
                .map(|d| (d.path().to_lowercase(), d.id.clone()))
                .collect();
            for d in docs {
                let path = d.path();
                let (by_id, by_path) = (have.get(&d.id), paths.get(&path.to_lowercase()));
                if let Some(old) = by_id.or_else(|| by_path.and_then(|id| have.get(id))) {
                    let (existing, incoming) = (hash(old), hash(&d));
                    let reason =
                        if by_id.is_some_and(|o| o.path().to_lowercase() != path.to_lowercase()) {
                            Some(Reason::IdElsewhere)
                        } else if by_path.is_some_and(|id| *id != d.id) {
                            Some(Reason::PathTaken)
                        } else {
                            (existing != incoming).then_some(Reason::Changed)
                        };
                    match reason {
                        None => report.skipped.push(path),
                        Some(reason) => report.conflicts.push(Conflict {
                            path,
                            reason,
                            existing,
                            incoming,
                        }),
                    }
                    continue;
                }
                let parent = match d.parent.as_str() {
                    "" => Some(String::new()),
                    p => paths.get(&p.to_lowercase()).cloned(),
                };
                let Some(parent) = parent else {
                    let reason = "parent not found".into();
                    report.refused.push(Refused { path, reason });
                    continue;
                };
                let body = serde_json::to_string(&d.body).unwrap_or_else(|_| "[]".into());
                if body.len() > MAX_BODY {
                    let reason = format!("body over {MAX_BODY} bytes");
                    report.refused.push(Refused { path, reason });
                    continue;
                }
                insert(c, &d, &parent, &body, now)?;
                paths.insert(path.to_lowercase(), d.id.clone());
                report.added.push(path);
                have.insert(d.id.clone(), d);
            }
            Ok(())
        })?;
        Ok(())
    }
}
/// Insert one node, its own settings and (if any) its body as revision 1.
fn insert(c: &Conn<'_>, d: &Doc, parent: &str, body: &str, now: i64) -> lilith_store::Result<()> {
    c.execute(
        "INSERT INTO content_nodes (id, parent_id, kind, slug, slug_key, title, position,
         status, publish_at, published_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
        params![
            d.id,
            parent,
            d.kind,
            d.slug,
            d.slug.to_lowercase(),
            d.title,
            d.order,
            d.status,
            d.publish_at,
            d.published_at,
            now
        ],
    )?;
    for (k, v) in &d.settings {
        c.execute(
            "INSERT INTO content_settings (node_id, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![d.id, k, v, now],
        )?;
    }
    if !d.body.is_empty() {
        c.execute(
            "INSERT INTO content_revisions (node_id, rev, body, author, restored_from, created_at)
             VALUES (?1, 1, ?2, 'import', NULL, ?3)",
            params![d.id, body, now],
        )?;
    }
    Ok(())
}
