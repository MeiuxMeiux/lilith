//! Import: merge a folder into the tree. Only INSERTs; no existing row is ever updated.
//! Files are read and validated first, then applied parents-first in one write.

use std::path::Path;

use super::doc::{media, Doc};
use super::walk::{walk, Found};
use super::{is_slug, sanitize, PortError, Portable, Refused, Report};
use crate::revisions::MAX_BLOCKS;
use crate::tree::{Kind, Status};

const MAX_SETTINGS: usize = 256;

fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_key(k: &str) -> bool {
    (1..=64).contains(&k.len())
        && k.bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
}

impl Portable {
    /// Validate one file into a sanitized document, or say why not.
    pub(super) fn validate(&self, f: &Found) -> Result<Doc, String> {
        let mut d: Doc = serde_json::from_slice(&f.bytes).map_err(|e| format!("bad json: {e}"))?;
        if !is_id(&d.id) {
            return Err("bad id".into());
        }
        d.kind.parse::<Kind>()?;
        let status: Status = d.status.parse()?;
        let segs_ok = d.parent.is_empty() || d.parent.split('/').all(is_slug);
        if !is_slug(&d.slug) || !segs_ok {
            return Err("bad slug or parent path".into());
        }
        if d.path() != f.path {
            return Err(format!(
                "front matter path {:?} does not match the file",
                d.path()
            ));
        }
        if d.settings.len() > MAX_SETTINGS || !d.settings.keys().all(|k| is_key(k)) {
            return Err("bad settings".into());
        }
        if status == Status::Scheduled && d.publish_at.is_none() {
            return Err("scheduled without publish_at".into());
        }
        if d.body.len() > MAX_BLOCKS {
            return Err(format!("more than {MAX_BLOCKS} blocks"));
        }
        d.body = sanitize::clean(&d.body, &self.cfg);
        d.media = media(&d.body);
        Ok(d)
    }

    /// Merge `folder` into the tree: add new nodes, skip identical ones, report
    /// conflicts and refused files. Existing rows are never changed.
    pub fn import(&self, folder: &Path) -> Result<Report, PortError> {
        let (found, refused) = walk(folder)?;
        let mut report = Report {
            refused,
            ..Report::default()
        };
        let mut docs = Vec::new();
        for f in &found {
            match self.validate(f) {
                Ok(d) => docs.push(d),
                Err(reason) => report.refused.push(Refused {
                    path: f.path.clone(),
                    reason,
                }),
            }
        }
        docs.sort_by_key(|d| (d.path().matches('/').count(), d.path()));
        self.merge(docs, &mut report)?;
        Ok(report)
    }
}
