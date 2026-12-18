//! Read views for the panel: each story with its live review lock (`null` when free).
//! The holder is the member's display id only. [`Desk::rows`] backs `GET /stories`,
//! [`Desk::view`] backs `GET /stories/{id}`.

use serde::{Deserialize, Serialize};

use crate::desk::{story_in, Desk};
use crate::error::{Error, Result};
use crate::lock::{live, Lock};
use crate::model::{Kind, State, Story, VIEW};

/// One list row: enough to render the story list without a fetch per story.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub id: String,
    pub kind: Kind,
    pub state: State,
    pub headline: String,
    pub author: String,
    pub updated_at: i64,
    pub lock: Option<Lock>,
}

/// A story plus its live lock.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Viewed {
    #[serde(flatten)]
    pub story: Story,
    pub lock: Option<Lock>,
}

/// A row as read (lock added after).
#[derive(Deserialize)]
struct Raw {
    id: String,
    kind: Kind,
    state: State,
    headline: String,
    author: String,
    updated_at: i64,
}

const ROWS: &str = "SELECT json_object('id', id, 'kind', kind, 'state', state,
    'headline', headline, 'author', author, 'updated_at', updated_at) FROM desk_stories
    WHERE state = ?1 ORDER BY updated_at DESC, id LIMIT 200";

impl Desk {
    /// Stories in `state` with their live locks, newest change first, at most 200
    /// (`desk.view`).
    pub fn rows(&self, actor: &str, state: State) -> Result<Vec<Row>> {
        self.need(actor, VIEW)?;
        let now = self.now();
        self.store.read(|c| {
            let raw = c.all::<(String,)>(ROWS, [state.as_str()])?;
            Ok(raw
                .into_iter()
                .map(|(j,)| {
                    let r: Raw = serde_json::from_str(&j)
                        .map_err(|e| Error::Bad(format!("stored story: {e}")))?;
                    let lock = live(c, &r.id, now)?;
                    let (id, kind, state, headline) = (r.id, r.kind, r.state, r.headline);
                    let (author, updated_at) = (r.author, r.updated_at);
                    Ok(Row {
                        id,
                        kind,
                        state,
                        headline,
                        author,
                        updated_at,
                        lock,
                    })
                })
                .collect::<Result<Vec<Row>>>())
        })?
    }

    /// One story with its live lock (`desk.view`).
    pub fn view(&self, actor: &str, id: &str) -> Result<Viewed> {
        self.need(actor, VIEW)?;
        let now = self.now();
        self.store.read(|c| {
            Ok((|| {
                let story = story_in(c, id)?;
                let lock = live(c, id, now)?;
                Ok(Viewed { story, lock })
            })())
        })?
    }
}
