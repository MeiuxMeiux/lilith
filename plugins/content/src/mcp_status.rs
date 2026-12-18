//! W7-04d `pages.set_status {id, to, at_ms?}` (`content.publish`): follows the Tree's
//! transitions (no archive) in the server's write transaction. W7-04e: a committed
//! publish hands its id to the host's publish observer via [`Hook`] in `after_tx`.

use lilith_mcp::{Call, Outcome, PluginTool, Spec, ToolError};
use lilith_sdk::caps::Ctx;
use lilith_store::params;
use serde_json::{json, Value};

use crate::mcp::{arg_str, node_json, node_of, refuse, spec, PLUGIN};
use crate::mcp_hook::Hook;
use crate::tree::{Clock, Status};

/// `pages.set_status {id, to, at_ms?}` -> node.
pub struct PagesSetStatus(pub(crate) Clock, pub(crate) Hook);

impl std::fmt::Debug for PagesSetStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PagesSetStatus")
    }
}

impl<H> PluginTool<H> for PagesSetStatus {
    fn plugin(&self) -> &str {
        PLUGIN
    }
    fn spec(&self) -> Spec {
        spec("pages.set_status")
    }
    fn call(&self, ctx: &Ctx<'_, H>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        use Status::*;
        let id = arg_str(call, "id")?;
        let to = match arg_str(call, "to")?.parse::<Status>() {
            Ok(Archived) | Err(_) => return Err(refuse("bad_status", json!({}))),
            Ok(s) => s,
        };
        let at = match call.args.get("at_ms") {
            None | Some(Value::Null) => None,
            Some(v) => Some(v.as_i64().ok_or_else(|| refuse("bad_at", json!({})))?),
        };
        let now = (self.0)();
        let from: &[Status] = match (to, at) {
            (Scheduled, Some(t)) if t > now => &[Draft, Scheduled],
            (Scheduled, _) | (_, Some(_)) => return Err(refuse("bad_at", json!({}))),
            (Published, None) => &[Draft, Scheduled],
            _ => &[Scheduled, Published, Archived],
        };
        let n = node_of(ctx, id)?;
        if !from.contains(&n.status) {
            let (f, t) = (n.status.as_str(), to.as_str());
            return Err(refuse("bad_transition", json!({"from": f, "to": t})));
        }
        let published = (to == Published).then_some(now);
        ctx.execute(
            "UPDATE content_nodes SET status = ?1, publish_at = ?2,
             published_at = COALESCE(?3, published_at), updated_at = ?4 WHERE id = ?5",
            params![to.as_str(), at, published, now, id],
        )?;
        let out = node_json(&node_of(ctx, id)?);
        if published.is_some() && !call.dry_run {
            self.1.note(id);
        }
        Ok(Outcome::Done(out))
    }
    fn after_tx(&self) {
        self.1.fire();
    }
}
