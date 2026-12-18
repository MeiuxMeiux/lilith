//! Loading a thread for one viewer. Held and shadow comments are seen only by their
//! author and moderators (with everything under them); a hidden comment keeps its
//! place but its body is withheld from everyone but moderators. Anonymous = `None`.

use std::collections::HashSet;

use lilith_store::params;

use super::body::Body;
use super::switch::on_in;
use super::thread::HIDDEN;
use super::{Comment, Comments, Error, Result, Thread};

/// id, parent, depth, author, body, mentions, status, created, edited, deleted,
/// hidden_at, shadow.
type Row = (
    String,
    Option<String>,
    i64,
    String,
    String,
    String,
    String,
    i64,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    i64,
);

impl Comments {
    /// The thread on `node` as anonymous visitors see it; `Error::Off` when off there.
    pub fn thread(&self, node: &str) -> Result<Thread> {
        self.thread_for(node, None)
    }

    /// The thread on `node` as `viewer` (a member id, `None` = anonymous) sees it.
    pub fn thread_for(&self, node: &str, viewer: Option<&str>) -> Result<Thread> {
        let lineage = self.lineage(node)?;
        let rows: Vec<(String,)> = self.read(|c| {
            if !on_in(c, &lineage)? {
                return Err(Error::Off);
            }
            // The store reads tuples of up to 4 columns: pack each row as one JSON array.
            Ok(c.all(
                "SELECT json_array(id, parent_id, depth, author_id, body, mentions, status,
                        created_at, edited_at, deleted_at, hidden_at, shadow)
                 FROM community_comments WHERE node_id = ?1 ORDER BY rowid",
                params![node],
            )?)
        })?;
        let moderator = viewer.is_some_and(|v| self.can_moderate(v));
        let mut cut: HashSet<String> = HashSet::new();
        let mut comments = Vec::new();
        for c in rows
            .iter()
            .filter_map(|(j,)| serde_json::from_str::<Row>(j).ok())
            .map(comment)
        {
            let mine = viewer == Some(c.author.as_str());
            let under_cut = c.parent.as_ref().is_some_and(|p| cut.contains(p));
            if under_cut || ((c.held || c.shadow) && !mine && !moderator) {
                cut.insert(c.id);
                continue;
            }
            comments.push(if c.hidden && !moderator && !c.deleted {
                withhold(c)
            } else {
                c
            });
        }
        Ok(Thread { comments })
    }

    /// The thread on `node` rendered to HTML for anonymous visitors.
    pub fn render(&self, node: &str) -> Result<String> {
        Ok(self.thread(node)?.html())
    }

    /// The thread on `node` rendered to HTML for `viewer`.
    pub fn render_for(&self, node: &str, viewer: Option<&str>) -> Result<String> {
        Ok(self.thread_for(node, viewer)?.html())
    }
}

fn withhold(mut c: Comment) -> Comment {
    c.body = Body::from_json(&serde_json::json!([{ "text": HIDDEN }]).to_string());
    c.mentions.clear();
    c
}

fn comment(r: Row) -> Comment {
    let (id, parent, depth, author, body, mentions, status, created_at, edited_at, del, hid, sh) =
        r;
    Comment {
        id,
        parent,
        depth,
        author,
        body: Body::from_json(&body),
        mentions: serde_json::from_str(&mentions).unwrap_or_default(),
        held: status == "held",
        hidden: hid.is_some(),
        shadow: sh != 0,
        created_at,
        edited_at,
        deleted: del.is_some(),
    }
}
