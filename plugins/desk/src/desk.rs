//! [`Desk`]: stories over the host-built handle walled to `desk_` (SECURITY-REVIEW-1
//! P9) with live ports (clock, RBAC; audit is the handle's sink). Filing a
//! pitch or a machine draft, reading, listing and editing draft fields live here; the
//! state machine is in `flow`, the review lock in `lock`, draft links in `links`.

use lilith_plugin_content::{Revisions, Tree};
use lilith_store::{params, Conn, PluginStore, Ulid};
use serde_json::Value;
use std::fmt;

use crate::error::{Error, Result};
use crate::model::{Kind, Origin, State, Story, PITCH, VIEW, WRITE};
use crate::ports::{Move, Ports};

/// The desk. Cheap to clone.
#[derive(Clone)]
pub struct Desk {
    pub(crate) store: PluginStore,
    pub(crate) ports: Ports,
    pub(crate) tree: Tree,
    pub(crate) revs: Revisions,
    /// Content node published stories go under (`None` = root).
    pub(crate) section: Option<String>,
}

impl fmt::Debug for Desk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Desk").finish_non_exhaustive()
    }
}

const SELECT: &str = "SELECT json_object('id', id, 'kind', kind, 'origin', origin,
    'state', state, 'headline', headline, 'byline', byline, 'splash', splash,
    'body', json(body), 'author', author, 'node_id', node_id,
    'created_at', created_at, 'updated_at', updated_at) FROM desk_stories WHERE id = ?1";

/// One story on `c`.
pub(crate) fn story_in(c: &Conn<'_>, id: &str) -> Result<Story> {
    let (j,) = c
        .opt::<(String,)>(SELECT, [id])?
        .ok_or_else(|| Error::NotFound(id.into()))?;
    serde_json::from_str(&j).map_err(|e| Error::Bad(format!("stored story: {e}")))
}

impl Desk {
    /// A desk over a store that ran desk + content migrations; content writes go
    /// through `tree` and `revs` (content's public API).
    pub fn new(store: PluginStore, ports: Ports, tree: Tree, revs: Revisions) -> Self {
        let section = None;
        Self {
            store,
            ports,
            tree,
            revs,
            section,
        }
    }

    /// Publish stories under this content node.
    pub fn with_section(mut self, node: &str) -> Self {
        self.section = Some(node.into());
        self
    }

    fn file(
        &self,
        actor: &str,
        kind: Kind,
        origin: Origin,
        state: State,
        headline: &str,
        body: &Value,
    ) -> Result<Story> {
        let (id, now, body) = (Ulid::new().to_string(), self.now(), body.to_string());
        self.write(|c| {
            c.execute(
                "INSERT INTO desk_stories (id, kind, origin, state, headline, body, author,
                 created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![
                    id,
                    kind.as_str(),
                    origin.as_str(),
                    state.as_str(),
                    headline,
                    body,
                    actor,
                    now
                ],
            )?;
            let m = Move {
                story: &id,
                act: "file",
                from: "new",
                to: state.as_str(),
                note: origin.as_str(),
            };
            self.record(c, actor, &m)?;
            story_in(c, &id)
        })
    }

    /// File a human pitch (`desk.pitch`).
    pub fn pitch(&self, actor: &str, kind: Kind, headline: &str) -> Result<Story> {
        self.need(actor, PITCH)?;
        self.file(
            actor,
            kind,
            Origin::Human,
            State::Pitch,
            headline,
            &Value::Array(vec![]),
        )
    }

    /// File a machine draft (`desk.write`): always news, straight to draft.
    pub fn machine_draft(&self, actor: &str, headline: &str, body: &Value) -> Result<Story> {
        self.need(actor, WRITE)?;
        crate::checklist::blocks_of(body)?;
        self.file(
            actor,
            Kind::News,
            Origin::Machine,
            State::Draft,
            headline,
            body,
        )
    }

    /// One story (`desk.view`).
    pub fn get(&self, actor: &str, id: &str) -> Result<Story> {
        self.need(actor, VIEW)?;
        self.store.read(|c| Ok(story_in(c, id)))?
    }

    /// Ids of stories in `state`, newest change first (`desk.view`).
    pub fn list(&self, actor: &str, state: State) -> Result<Vec<String>> {
        self.need(actor, VIEW)?;
        let q =
            "SELECT id FROM desk_stories WHERE state = ?1 ORDER BY updated_at DESC, id LIMIT 200";
        let rows = self
            .store
            .read(|c| c.all::<(String,)>(q, [state.as_str()]))?;
        Ok(rows.into_iter().map(|(id,)| id).collect())
    }
}
