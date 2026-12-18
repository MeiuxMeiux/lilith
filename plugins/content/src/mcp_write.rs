//! W7-04d write tool `pages.save_blocks` (`content.edit`): appends a revision after the
//! admin API's checks (size, count, every block renderable, `base_rev` = latest);
//! `pages.set_status` lives in `mcp_status`. Both run in the
//! server's write transaction (one `BEGIN IMMEDIATE`, so check-then-insert is atomic);
//! dry runs roll it back.

use lilith_mcp::{Call, Outcome, PluginTool, Spec, ToolError};
use lilith_sdk::caps::Ctx;
use lilith_store::params;
use serde_json::{json, Value};

use crate::blocks::{lower_all, ContentBlock, RenderCfg, SkinBlock, PLACEHOLDER};
use crate::mcp::PLUGIN;
use crate::mcp::{arg_str, latest_rev, node_of, refuse, spec, MAX_BLOCKS, MAX_BYTES};
use crate::revisions_rows::{body_of, COLS};
use crate::tree::Clock;

/// `pages.save_blocks {id, base_rev, blocks}` -> `{rev}`.
pub struct PagesSaveBlocks(pub(crate) Clock);

impl std::fmt::Debug for PagesSaveBlocks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PagesSaveBlocks")
    }
}

/// True when `b` or any block nested in it is the placeholder.
fn has_placeholder(b: &SkinBlock) -> bool {
    match b {
        SkinBlock::Paragraph { text } => text == PLACEHOLDER,
        SkinBlock::Columns { columns } => columns.iter().flatten().any(has_placeholder),
        _ => false,
    }
}

/// The first block that would render as the placeholder: `(index, reason)`.
pub fn first_bad(blocks: &[Value], cfg: &RenderCfg) -> Option<(usize, &'static str)> {
    let lowered = lower_all(blocks, cfg);
    lowered
        .iter()
        .zip(blocks)
        .enumerate()
        .find_map(|(i, (s, raw))| {
            let reason = match ContentBlock::parse(raw) {
                None => "malformed",
                Some(_) if has_placeholder(s) => "unrenderable",
                Some(_) => return None,
            };
            Some((i, reason))
        })
}

impl<H> PluginTool<H> for PagesSaveBlocks {
    fn plugin(&self) -> &str {
        PLUGIN
    }
    fn spec(&self) -> Spec {
        spec("pages.save_blocks")
    }
    fn call(&self, ctx: &Ctx<'_, H>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        let id = arg_str(call, "id")?;
        let Some(base) = call.args.get("base_rev").and_then(Value::as_i64) else {
            return Err(ToolError::BadArgs("base_rev: integer required".into()));
        };
        let Some(blocks) = call.args.get("blocks").and_then(Value::as_array) else {
            return Err(ToolError::BadArgs("blocks: array required".into()));
        };
        let size = serde_json::to_string(blocks).map_or(usize::MAX, |s| s.len());
        if size > MAX_BYTES {
            return Err(refuse("too_large", json!({ "max": MAX_BYTES })));
        }
        if blocks.len() > MAX_BLOCKS {
            return Err(refuse("too_many_blocks", json!({ "max": MAX_BLOCKS })));
        }
        if let Some((index, reason)) = first_bad(blocks, &RenderCfg::default()) {
            return Err(refuse(
                "bad_block",
                json!({"index": index, "reason": reason}),
            ));
        }
        node_of(ctx, id)?;
        let current = latest_rev(ctx, id)?;
        if current != base {
            return Err(refuse("stale", json!({ "current": current })));
        }
        let body =
            body_of(blocks).map_err(|e| refuse("bad_body", json!({"reason": e.to_string()})))?;
        let author = format!("agent:{}", call.principal.token);
        let rev = current + 1;
        let none: Option<i64> = None;
        ctx.execute(
            &format!("INSERT INTO content_revisions ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"),
            params![id, rev, body, author, none, (self.0)()],
        )?;
        Ok(Outcome::Done(json!({ "rev": rev, "restored_from": null })))
    }
}
