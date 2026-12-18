//! The state machine: [`Desk::act`] looks the move up in [`TRANSITIONS`], checks its
//! permission live, honours the review lock, runs the publish checklist and writes
//! through content's API on publish. The state change, its log row and its audit
//! event commit in one transaction. Nothing is deleted: rejected is a state.
//!
//! [`TRANSITIONS`]: crate::model::TRANSITIONS

use lilith_plugin_content::Kind as NodeKind;
use lilith_store::params;

use crate::checklist;
use crate::desk::{story_in, Desk};
use crate::error::{Error, Result};
use crate::model::{find, Action, State, Story};
use crate::ports::Move;

/// Lowercase words joined by '-', at most 60 bytes, then a unique suffix.
fn slug_of(headline: &str, id: &str) -> String {
    let mut s = String::new();
    for w in headline
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if s.len() + w.len() > 60 {
            break;
        }
        if !s.is_empty() {
            s.push('-');
        }
        s.push_str(&w.to_ascii_lowercase());
    }
    let tail = id.get(id.len().saturating_sub(8)..).unwrap_or(id);
    match s.is_empty() {
        true => format!("story-{}", tail.to_ascii_lowercase()),
        false => format!("{s}-{}", tail.to_ascii_lowercase()),
    }
}

impl Desk {
    /// Move story `id` by `action` as `actor`. Illegal moves are [`Error::Illegal`],
    /// a missing permission [`Error::Forbidden`], another editor's live review lock
    /// [`Error::Locked`], a failed publish checklist [`Error::Checklist`].
    pub fn act(&self, actor: &str, id: &str, action: Action, note: &str) -> Result<Story> {
        let now = self.now();
        let s = self.store.read(|c| Ok(story_in(c, id)))??;
        let t = find(s.state, action).ok_or(Error::Illegal {
            from: s.state,
            action,
        })?;
        self.need(actor, t.perm)?;
        if s.state == State::Pending {
            self.store
                .read(|c| Ok(crate::lock::free_for(c, id, actor, now)))??;
        }
        let node = match action {
            Action::Publish => Some(self.publish_node(&s)?),
            _ => None,
        };
        let r = self.write(|c| {
            let cur = story_in(c, id)?;
            if cur.state != t.from {
                return Err(Error::Illegal {
                    from: cur.state,
                    action,
                });
            }
            if cur.state == State::Pending {
                crate::lock::free_for(c, id, actor, now)?;
            }
            c.execute(
                "UPDATE desk_stories SET state = ?2, node_id = COALESCE(?3, node_id),
                 updated_at = ?4 WHERE id = ?1",
                params![id, t.to.as_str(), node, now],
            )?;
            let m = Move {
                story: id,
                act: action.as_str(),
                from: t.from.as_str(),
                to: t.to.as_str(),
                note,
            };
            self.record(c, actor, &m)?;
            story_in(c, id)
        });
        if let (Err(_), Some(n)) = (&r, &node) {
            // The desk refused after content wrote: archive (never delete) the node.
            let _ = self.tree.archive(n);
        }
        r
    }

    /// Run the checklist, then create, fill and publish a content post. Returns its id.
    fn publish_node(&self, s: &Story) -> Result<String> {
        let checks = checklist::run(s);
        let failed = checklist::blocking(&checks);
        if !failed.is_empty() {
            return Err(Error::Checklist(failed));
        }
        let blocks = checklist::blocks_of(&s.body)?;
        let ce = |e: &dyn std::fmt::Display| Error::Content(e.to_string());
        let slug = slug_of(&s.headline, &s.id);
        let parent = self.section.as_deref();
        let node = self
            .tree
            .create(parent, NodeKind::Post, &slug, &s.headline)
            .map_err(|e| ce(&e))?;
        let fill = || -> std::result::Result<(), String> {
            self.revs
                .save(&node.id, &blocks, &s.author)
                .map_err(|e| e.to_string())?;
            let set = |k: &str, v: &str| {
                self.tree
                    .set_setting(&node.id, k, v)
                    .map_err(|e| e.to_string())
            };
            set("desk.story", &s.id)?;
            set("desk.byline", &s.byline)?;
            set("desk.splash", &s.splash)?;
            set("desk.kind", s.kind.as_str())?;
            self.tree
                .publish(&node.id)
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        if let Err(e) = fill() {
            let _ = self.tree.archive(&node.id);
            return Err(Error::Content(e));
        }
        Ok(node.id)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn slugs_are_short_and_unique() {
        let s = super::slug_of("Nocturne ships: night mode, at last!", "01ABCDEFGH12345678");
        assert_eq!(s, "nocturne-ships-night-mode-at-last-12345678");
        assert_eq!(super::slug_of("!!!", "01XY"), "story-01xy");
    }
}
