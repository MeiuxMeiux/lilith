//! A product server's `seed` (DOGFOOD-06): fixture pages (`site/`) -> a NEW portable
//! folder -> [`Portable::import`] (or [`Portable::update`]). One summary line on success;
//! any conflict left is an error that names each page and what to do about it.

use std::path::Path;

use super::fixture::convert;
use super::update::{Hold, Updated};
use super::{Conflict, Portable, Reason};

fn why(c: &Conflict, held: Option<&Hold>, update: bool) -> String {
    match (held, c.reason) {
        (Some(Hold::EditedSinceImport { author }), _) => {
            format!("edited since import (latest revision by {author}); not overwritten")
        }
        (Some(Hold::NotInBody), _) => "title, settings or status changed; never overwritten".into(),
        (Some(Hold::TooLarge), _) => "new body over the size cap".into(),
        (None, Reason::Changed) if !update => "changed; `seed --update` adds a revision".into(),
        (None, Reason::Changed) => "changed".into(),
        (None, Reason::IdElsewhere) => "its id exists at another path".into(),
        (None, Reason::PathTaken) => "its path is held by another page".into(),
    }
}

/// Convert `site` into the NEW folder `folder` (kept) and import it; with `update`,
/// changed pages only the import wrote get a new revision.
pub fn seed_site(
    port: &Portable,
    site: &Path,
    folder: &Path,
    update: bool,
) -> Result<String, String> {
    convert(site, folder).map_err(|e| format!("{}: {e}", site.display()))?;
    let u = match update {
        true => port.update(folder),
        false => port.import(folder).map(|report| Updated {
            report,
            ..Updated::default()
        }),
    };
    let u = u.map_err(|e| e.to_string())?;
    let r = &u.report;
    let (a, s, c, v) = (
        r.added.len(),
        r.skipped.len(),
        r.conflicts.len(),
        u.revised.len(),
    );
    let line = format!("site: {a} added, {s} skipped, {v} revised, {c} conflicts");
    let refused = r
        .refused
        .iter()
        .map(|f| format!("\n  {} refused: {}", f.path, f.reason));
    let mut text = format!(
        "{line} (from {}){}",
        folder.display(),
        refused.collect::<String>()
    );
    if r.conflicts.is_empty() {
        return Ok(text);
    }
    for c in &r.conflicts {
        let held = u.held.iter().find(|h| h.path == c.path).map(|h| &h.hold);
        text += &format!("\n  {}: {}", c.path, why(c, held, update));
    }
    Err(text)
}
