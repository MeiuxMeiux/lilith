//! W7-04d read tools (`content.view`): `pages.list {parent?}` and `pages.get {id}`.
//! They run in the server's read transaction (writes refused there).

use lilith_mcp::{Call, Outcome, PluginTool, Spec, ToolError};
use lilith_sdk::caps::Ctx;
use lilith_store::params;
use serde_json::{json, Value};

use crate::mcp::{arg_str, children, latest_rev, node_json, node_of, spec, PLUGIN};
use crate::revisions_rows::{from_row, Row, COLS};

/// `pages.list {parent?}` -> `[{id, slug, title, status, children}]`.
#[derive(Debug, Clone, Copy)]
pub struct PagesList;

impl<H> PluginTool<H> for PagesList {
    fn plugin(&self) -> &str {
        PLUGIN
    }
    fn spec(&self) -> Spec {
        spec("pages.list")
    }
    fn call(&self, ctx: &Ctx<'_, H>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        let parent = match call.args.get("parent") {
            None | Some(Value::Null) => "",
            Some(_) => arg_str(call, "parent")?,
        };
        if !parent.is_empty() {
            node_of(ctx, parent)?;
        }
        let counts: Vec<(String, i64)> = ctx.all(
            "SELECT parent_id, count(*) FROM content_nodes WHERE parent_id IN
             (SELECT id FROM content_nodes WHERE parent_id = ?1) GROUP BY parent_id",
            params![parent],
        )?;
        let rows = children(ctx, parent)?.into_iter().map(|n| {
            let kids = counts.iter().find(|c| c.0 == n.id).map_or(0, |c| c.1);
            let status = n.status.as_str();
            json!({"id": n.id, "slug": n.slug, "title": n.title, "status": status, "children": kids})
        });
        Ok(Outcome::Done(json!({ "pages": rows.collect::<Vec<_>>() })))
    }
}

/// `pages.get {id}` -> `{node, rev, blocks}` (rev 0, `[]` before the first save).
#[derive(Debug, Clone, Copy)]
pub struct PagesGet;

impl<H> PluginTool<H> for PagesGet {
    fn plugin(&self) -> &str {
        PLUGIN
    }
    fn spec(&self) -> Spec {
        spec("pages.get")
    }
    fn call(&self, ctx: &Ctx<'_, H>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        let id = arg_str(call, "id")?;
        let n = node_of(ctx, id)?;
        let rev = latest_rev(ctx, id)?;
        let sql = format!("SELECT {COLS} FROM content_revisions WHERE node_id = ?1 AND rev = ?2");
        let mut got: Vec<Row> = ctx.all(&sql, params![id, rev])?;
        let blocks = match got.pop() {
            Some(r) => {
                from_row(r)
                    .map_err(|e| ToolError::Refused(e.to_string()))?
                    .blocks
            }
            None => Vec::new(),
        };
        Ok(Outcome::Done(
            json!({ "node": node_json(&n), "rev": rev, "blocks": blocks }),
        ))
    }
}
