//! Status changes and scheduled publish. There is no delete: archive keeps the row.
//!
//! Scheduling: [`Tree::schedule`] stores `publish_at`; the `content.publish` job
//! ([`PUBLISH_JOB`]) runs [`Tree::publish_due`], which flips every due scheduled node
//! with a guarded `WHERE status = 'scheduled'` update, so each node fires exactly once
//! however often the job runs. The host enqueues the job on its tick with the
//! idempotency key [`tick_key`] (one job per minute).

use lilith_store::params;

use super::nodes::get_in;
use super::{Error, Node, Result, Status, Tree};

/// Job kind that publishes due scheduled nodes (starts with the plugin id).
pub const PUBLISH_JOB: &str = "content.publish";

/// Idempotency key for the `content.publish` job enqueued at `now_ms` (per minute).
pub fn tick_key(now_ms: i64) -> String {
    format!("tick:{}", now_ms.div_euclid(60_000))
}

/// SQL true when node `n` (a column or `?1`) still holds a `{{fill:` placeholder (DS-56) in
/// its title, a setting or its newest revision: such a node never goes public.
fn unfilled_sql(n: &str) -> String {
    let rev = format!("rev = (SELECT MAX(rev) FROM content_revisions WHERE node_id = {n})");
    format!(
        "(EXISTS (SELECT 1 FROM content_nodes WHERE id = {n} AND instr(title, '{{{{fill:') > 0)
         OR EXISTS (SELECT 1 FROM content_settings WHERE node_id = {n} AND instr(value, '{{{{fill:') > 0)
         OR EXISTS (SELECT 1 FROM content_revisions WHERE node_id = {n} AND {rev}
           AND instr(body, '{{{{fill:') > 0))"
    )
}

impl Tree {
    /// Change status if `from` allows it; sets `publish_at`/`published_at` as given.
    fn shift(&self, id: &str, from: &[Status], to: Status, at: Option<i64>) -> Result<Node> {
        let now = self.now();
        self.write(|c| {
            let node = get_in(c, id)?;
            let (held,): (bool,) = c.one(&format!("SELECT {}", unfilled_sql("?1")), params![id])?;
            if held && matches!(to, Status::Published | Status::Scheduled) {
                return Err(Error::Unfilled(id.into()));
            }
            if !from.contains(&node.status) {
                return Err(Error::Transition {
                    from: node.status,
                    to,
                });
            }
            let published = (to == Status::Published).then_some(now);
            c.execute(
                "UPDATE content_nodes SET status = ?1, publish_at = ?2,
                 published_at = COALESCE(?3, published_at), updated_at = ?4 WHERE id = ?5",
                params![to.as_str(), at, published, now, id],
            )?;
            get_in(c, id)
        })
    }

    /// Publish now (from draft or scheduled); the observer hears of it after commit.
    pub fn publish(&self, id: &str) -> Result<Node> {
        use Status::*;
        let node = self.shift(id, &[Draft, Scheduled], Published, None)?;
        self.notify(std::slice::from_ref(&node.id));
        Ok(node)
    }

    /// Publish at `at_ms` via the `content.publish` job (from draft or scheduled).
    pub fn schedule(&self, id: &str, at_ms: i64) -> Result<Node> {
        use Status::*;
        self.shift(id, &[Draft, Scheduled], Scheduled, Some(at_ms))
    }

    /// Back to draft: unschedule, unpublish, or restore from the archive.
    pub fn to_draft(&self, id: &str) -> Result<Node> {
        use Status::*;
        self.shift(id, &[Scheduled, Published, Archived], Draft, None)
    }

    /// Archive (never delete): the row, its slug and its settings are kept.
    pub fn archive(&self, id: &str) -> Result<Node> {
        use Status::*;
        self.shift(id, &[Draft, Scheduled, Published], Archived, None)
    }

    /// Publish every scheduled node whose time has come; returns their ids. Running
    /// it again publishes nothing new (each update is guarded by the status). The
    /// observer hears of the ids after commit.
    pub fn publish_due(&self) -> Result<Vec<String>> {
        let now = self.now();
        let ids = self.write(|c| {
            let sql = format!(
                "SELECT id FROM content_nodes WHERE status = 'scheduled' AND publish_at <= ?1
                 AND NOT {} ORDER BY publish_at, id",
                unfilled_sql("content_nodes.id")
            );
            let due: Vec<(String,)> = c.all(&sql, params![now])?;
            let mut out = Vec::new();
            for (id,) in due {
                let n = c.execute(
                    "UPDATE content_nodes SET status = 'published', published_at = ?1,
                     updated_at = ?1 WHERE id = ?2 AND status = 'scheduled'",
                    params![now, id],
                )?;
                if n == 1 {
                    out.push(id);
                }
            }
            Ok(out)
        })?;
        self.notify(&ids);
        Ok(ids)
    }
}
