//! Posting: bot check (K1-09 hook), live member check, per-author rate limit, body
//! check, node exists and has comments on, then one insert. A reply past the depth
//! limit attaches to the ancestor at `limit - 1`, so it lands at the deepest level.
//! With moderation on, the gate refuses bans and sets the held/shadow marks. The
//! injection scan holds or rejects first; `path` = the parent's path + '/' + own id.

use lilith_store::{params, Conn, Ulid};
use serde_json::Value;

use super::body::Body;
use super::config::depth_in;
use super::scan::screen;
use super::switch::on_in;
use super::{Comments, Error, Result};

/// A comment to post. `proof` is the K1-09 form/PoW token for the bot check.
#[derive(Debug, Clone)]
pub struct NewComment {
    pub node: String,
    pub parent: Option<String>,
    pub author: String,
    pub body: Value,
    pub proof: String,
}

/// (node_id, parent_id, depth, deleted) of one comment.
type Meta = (String, Option<String>, i64, Option<i64>);

pub(super) fn meta(c: &Conn<'_>, id: &str) -> Result<Meta> {
    c.opt(
        "SELECT node_id, parent_id, depth, deleted_at FROM community_comments WHERE id = ?1",
        params![id],
    )?
    .ok_or_else(|| Error::NoComment(id.into()))
}

/// Where a reply to `parent` goes: (parent id, depth) under `limit`.
fn place(
    c: &Conn<'_>,
    node: &str,
    parent: Option<&str>,
    limit: u32,
) -> Result<(Option<String>, i64)> {
    let Some(p) = parent else {
        return Ok((None, 1));
    };
    let (pnode, mut up, mut depth, deleted) = meta(c, p)?;
    if pnode != node {
        return Err(Error::NoComment(p.into()));
    }
    if deleted.is_some() {
        return Err(Error::Deleted);
    }
    let limit = i64::from(limit);
    let mut at = Some(p.to_string());
    // Climb until the parent sits at limit - 1 (or the top for limit 1).
    while depth >= limit {
        let Some(next) = up.clone() else {
            at = None;
            break;
        };
        let (_, u, d, _) = meta(c, &next)?;
        (at, up, depth) = (Some(next), u, d);
    }
    if limit == 1 {
        return Ok((None, 1));
    }
    let depth = at.as_ref().map_or(0, |_| depth);
    Ok((at, depth + 1))
}

impl Comments {
    /// Post a comment; returns its id.
    pub fn post(&self, n: &NewComment) -> Result<String> {
        if !(self.ports.bot_check)(&n.proof) {
            return Err(Error::Bot);
        }
        if n.author.is_empty() || !(self.ports.is_member)(&n.author) {
            return Err(Error::NotMember);
        }
        if !self.limiter.admit(&n.author) {
            return Err(Error::RateLimited);
        }
        let body = Body::parse(&n.body)?;
        let ids = body.mentions(&self.ports.resolve);
        let mentions = serde_json::to_string(&ids).map_err(|_| Error::Bad("mentions"))?;
        let lineage = self.lineage(&n.node)?;
        let now = self.now();
        let id = Ulid::new().to_string();
        self.write(|c| {
            if !on_in(c, &lineage)? {
                return Err(Error::Off);
            }
            let suspect = screen(c, &body)?;
            let (parent, depth) = place(c, &n.node, n.parent.as_deref(), depth_in(c)?)?;
            let path = match &parent {
                Some(p) => {
                    let (pp,): (Option<String>,) = c.one(
                        "SELECT path FROM community_comments WHERE id = ?1",
                        params![p],
                    )?;
                    format!("{}/{id}", pp.unwrap_or_else(|| p.clone()))
                }
                None => id.clone(),
            };
            // Moderation hook (N7-04): ban refusal, hold rules, shadow mark.
            let (status, shadow) = self.gate(c, &n.author, &body, ids.len())?;
            let status = if suspect { "held" } else { status };
            c.execute(
                "INSERT INTO community_comments (id, node_id, parent_id, depth, author_id,
                 body, mentions, created_at, status, shadow, path)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    n.node,
                    parent,
                    depth,
                    n.author,
                    body.to_json(),
                    mentions,
                    now,
                    status,
                    i64::from(shadow),
                    path
                ],
            )?;
            Ok(())
        })?;
        Ok(id)
    }
}
