//! W7-03 agent tools (MCP), scope `dantalion.ingest`: `dantalion.ingest {items}` stages
//! schema-checked items (never the archive: a person or a rule promotes) and
//! `dantalion.staged` lists what waits. Both run on the bound `caps::Ctx` in the
//! server's transaction (dry runs roll back). Staged by `agent:<token id>`; review G4:
//! `dantalion.staged` lists only the calling token's own rows (an agent never sees what
//! another agent staged).

use lilith_mcp::{Call, Outcome, PluginTool, Scope, Spec, ToolError};
use lilith_sdk::caps::Ctx;
use lilith_sdk::McpTool;
use serde_json::{json, Value};

use crate::ingest;
use crate::staging::{payload, STAGE};

const NAMES: [(&str, &str, bool); 2] = [
    (
        "dantalion.ingest",
        "Stage archive items {items:[...]} for a person to promote.",
        true,
    ),
    (
        "dantalion.staged",
        "List your own staged items waiting for promotion (oldest first, 100).",
        false,
    ),
];

/// The manifest-side descriptors (`Plugin::mcp_tools`).
pub fn descriptors() -> Vec<McpTool> {
    NAMES
        .iter()
        .map(|(n, d, _)| McpTool {
            name: (*n).into(),
            description: (*d).into(),
        })
        .collect()
}

fn spec(i: usize) -> Spec {
    let (name, description, mutating) = NAMES[i];
    let input = match mutating {
        true => {
            json!({"type": "object", "properties": {"items": {"type": "array", "items": {"type": "object"}}},
                       "required": ["items"], "additionalProperties": false})
        }
        false => json!({"type": "object", "properties": {}, "additionalProperties": false}),
    };
    let caps = match mutating {
        true => vec!["store:read".into(), "store:write".into()],
        false => vec!["store:read".into()],
    };
    Spec {
        name: name.into(),
        description: description.into(),
        scope: Scope::DantalionIngest,
        caps,
        mutating,
        input,
    }
}

/// `dantalion.ingest {items}` -> `{staged: [seq], refused: [[index, reason]]}`.
pub struct Ingest(pub crate::Clock);

impl std::fmt::Debug for Ingest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ingest")
    }
}

impl<H> PluginTool<H> for Ingest {
    fn plugin(&self) -> &str {
        crate::PLUGIN
    }
    fn spec(&self) -> Spec {
        spec(0)
    }
    fn call(&self, ctx: &Ctx<'_, H>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        let body = json!({ "items": call.args.get("items").cloned().unwrap_or(Value::Null) });
        let checked = ingest::parse(&body.to_string()).map_err(ToolError::BadArgs)?;
        let (by, now) = (format!("agent:{}", call.principal.token), (self.0)());
        let (mut staged, mut refused) = (vec![], vec![]);
        for (n, r) in checked.iter().enumerate() {
            match r {
                Ok(ok) => {
                    let p = payload(ok);
                    let row: Vec<(i64,)> = ctx.all(STAGE, &[&ok.item.id, &by, &p, &now])?;
                    staged.extend(row.into_iter().map(|r| r.0));
                }
                Err(e) => refused.push(json!([n, e])),
            }
        }
        Ok(Outcome::Done(
            json!({ "staged": staged, "refused": refused }),
        ))
    }
}

/// `dantalion.staged {}` -> `{rows: [{seq, item_id, staged_by}]}`, this token's rows only.
#[derive(Debug)]
pub struct Staged;

impl<H> PluginTool<H> for Staged {
    fn plugin(&self) -> &str {
        crate::PLUGIN
    }
    fn spec(&self) -> Spec {
        spec(1)
    }
    fn call(&self, ctx: &Ctx<'_, H>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        let q = "SELECT seq, item_id, staged_by FROM dantalion_staging
                 WHERE status = 'staged' AND staged_by = ?1 ORDER BY seq LIMIT 100";
        let by = format!("agent:{}", call.principal.token);
        let rows: Vec<(i64, String, String)> = ctx.all(q, &[&by])?;
        let rows: Vec<Value> = rows
            .into_iter()
            .map(|(s, i, b)| json!({"seq": s, "item_id": i, "staged_by": b}))
            .collect();
        Ok(Outcome::Done(json!({ "rows": rows })))
    }
}
