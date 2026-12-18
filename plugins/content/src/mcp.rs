//! W7-04d agent tools (MCP): `pages.list`, `pages.get`, `pages.save_blocks`,
//! `pages.set_status`. Each runs on the plugin's bound `caps::Ctx` (own tables only,
//! the server's transaction; dry runs roll back), never on a raw connection. Rules and
//! error codes mirror the admin pages API so agents and the admin UI agree:
//! refusals are `refused: {"error": <code>, ...}` (`unknown_page`, `stale` + `current`,
//! `bad_block` + `index` + `reason`, `too_many_blocks`, `too_large`, `bad_status`,
//! `bad_at`, `bad_transition` + `from` + `to`). Archive, delete and restore are not
//! offered to agents. Authors are `agent:<token id>`.

use std::sync::Arc;

use lilith_mcp::{Call, PluginTool, Scope, Spec, ToolError};
use lilith_sdk::caps::Ctx;
use lilith_sdk::McpTool;
use lilith_store::params;
use serde_json::{json, Map, Value};

use crate::mcp_hook::Hook;
use crate::tree::{Clock, Node, Observer};

pub use crate::mcp_read::{PagesGet, PagesList};
pub use crate::mcp_status::PagesSetStatus;
pub use crate::mcp_write::PagesSaveBlocks;

/// Largest blocks request (bytes of JSON) and block count, as the admin API.
pub const MAX_BYTES: usize = 256 * 1024;
pub const MAX_BLOCKS: usize = 200;

/// The plugin id every tool answers to.
pub(crate) const PLUGIN: &str = "content";

/// Name, description, scope, mutating, input schema of every tool.
#[rustfmt::skip]
fn table() -> [(&'static str, &'static str, Scope, bool, Value); 4] {
    let id = json!({"type": "string"});
    [
        ("pages.list", "List child pages of `parent` (omit for the root).",
         Scope::ContentView, false,
         json!({"type": "object", "properties": {"parent": id}, "additionalProperties": false})),
        ("pages.get", "One page node plus its latest revision {rev, blocks}.",
         Scope::ContentView, false,
         json!({"type": "object", "properties": {"id": id}, "required": ["id"], "additionalProperties": false})),
        ("pages.save_blocks", "Save blocks as a new revision; base_rev must be the latest rev.",
         Scope::ContentEdit, true,
         json!({"type": "object", "properties": {"id": id, "base_rev": {"type": "integer"},
                "blocks": {"type": "array", "items": {"type": "object"}}},
                "required": ["id", "base_rev", "blocks"], "additionalProperties": false})),
        ("pages.set_status", "Move a page to draft, published or scheduled (needs at_ms).",
         Scope::ContentPublish, true,
         json!({"type": "object", "properties": {"id": id,
                "to": {"type": "string", "enum": ["draft", "published", "scheduled"]},
                "at_ms": {"type": "integer"}}, "required": ["id", "to"], "additionalProperties": false})),
    ]
}

/// The manifest-side descriptors (`Plugin::mcp_tools`).
pub fn descriptors() -> Vec<McpTool> {
    table()
        .into_iter()
        .map(|(n, d, ..)| McpTool {
            name: n.into(),
            description: d.into(),
        })
        .collect()
}

/// The spec of tool `name` (always one of [`table`]).
pub(crate) fn spec(name: &str) -> Spec {
    let (name, description, scope, mutating, input) = table()
        .into_iter()
        .find(|t| t.0 == name)
        .expect("tool in table");
    let caps = match mutating {
        true => vec!["store:read".into(), "store:write".into()],
        false => vec!["store:read".into()],
    };
    #[rustfmt::skip]
    return Spec { name: name.into(), description: description.into(), scope, caps, mutating, input };
}

/// Every handler, for the host's `bind_plugin_tools`; `clock` stamps writes and
/// judges `at_ms`. `on_publish` (the host's publish observer) gets the ids a committed
/// `pages.set_status` published, after the transaction (never on dry run or refusal).
pub fn tools<H: 'static>(
    clock: Clock,
    on_publish: Option<Observer>,
) -> Vec<Arc<dyn PluginTool<H>>> {
    vec![
        Arc::new(PagesList),
        Arc::new(PagesGet),
        Arc::new(PagesSaveBlocks(clock.clone())),
        Arc::new(PagesSetStatus(clock, Hook::new(on_publish))),
    ]
}

/// A refusal with a JSON body `{"error": code, ..extra}`.
pub(crate) fn refuse(code: &str, extra: Value) -> ToolError {
    let mut m = Map::new();
    m.insert("error".into(), code.into());
    if let Value::Object(x) = extra {
        m.extend(x);
    }
    ToolError::Refused(Value::Object(m).to_string())
}

/// A required string argument.
pub(crate) fn arg_str<'a>(call: &'a Call<'_>, key: &str) -> Result<&'a str, ToolError> {
    call.args
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::BadArgs(format!("{key}: string required")))
}

const COLS: &str = "id, parent_id, kind, slug, title, position, status, publish_at, published_at";

/// One node, or `unknown_page`.
pub(crate) fn node_of<H>(ctx: &Ctx<'_, H>, id: &str) -> Result<Node, ToolError> {
    let sql = format!("SELECT {COLS} FROM content_nodes WHERE id = ?1");
    let mut rows: Vec<Node> = ctx.all(&sql, params![id])?;
    rows.pop().ok_or_else(|| refuse("unknown_page", json!({})))
}

/// Children of `parent` ('' = root), in order.
pub(crate) fn children<H>(ctx: &Ctx<'_, H>, parent: &str) -> Result<Vec<Node>, ToolError> {
    let sql =
        format!("SELECT {COLS} FROM content_nodes WHERE parent_id = ?1 ORDER BY position, id");
    Ok(ctx.all(&sql, params![parent])?)
}

/// One node as JSON (same shape as the admin API).
pub(crate) fn node_json(n: &Node) -> Value {
    json!({
        "id": n.id, "parent": n.parent.clone().unwrap_or_default(), "kind": n.kind.as_str(),
        "slug": n.slug, "title": n.title, "position": n.position, "status": n.status.as_str(),
        "publish_at": n.publish_at, "published_at": n.published_at,
    })
}

/// The latest revision number of `id` (0 before the first save).
pub(crate) fn latest_rev<H>(ctx: &Ctx<'_, H>, id: &str) -> Result<i64, ToolError> {
    let sql = "SELECT COALESCE(MAX(rev), 0) FROM content_revisions WHERE node_id = ?1";
    let r: Vec<(i64,)> = ctx.all(sql, params![id])?;
    Ok(r.first().map_or(0, |r| r.0))
}
