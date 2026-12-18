//! Editing draft fields: open stories only, never under another editor's live
//! review lock; each edit is logged and audited with the change.

use lilith_store::params;

use crate::desk::{story_in, Desk};
use crate::error::{Error, Result};
use crate::model::{Edit, State, Story, WRITE};

impl Desk {
    /// Change draft fields (`desk.write`) while the story is open and nobody else
    /// holds the review lock.
    pub fn edit(&self, actor: &str, id: &str, e: &Edit) -> Result<Story> {
        self.need(actor, WRITE)?;
        if let Some(b) = &e.body {
            crate::checklist::blocks_of(b)?;
        }
        let now = self.now();
        self.write(|c| {
            let s = story_in(c, id)?;
            if matches!(s.state, State::Published | State::Rejected) {
                return Err(Error::Bad(format!("a {} story is closed", s.state)));
            }
            crate::lock::free_for(c, id, actor, now)?;
            let body = e.body.as_ref().unwrap_or(&s.body).to_string();
            c.execute(
                "UPDATE desk_stories SET headline = ?2, byline = ?3, splash = ?4, body = ?5,
                 updated_at = ?6 WHERE id = ?1",
                params![
                    id,
                    e.headline.as_deref().unwrap_or(&s.headline),
                    e.byline.as_deref().unwrap_or(&s.byline),
                    e.splash.as_deref().unwrap_or(&s.splash),
                    body,
                    now
                ],
            )?;
            self.note(c, id, s.state.as_str(), "edit", actor, "")?;
            story_in(c, id)
        })
    }
}
