//! Host rig fixtures: the Nocturne notes + mail plugins and notes tools that reach the
//! database only through their `caps::Ctx`.

use std::sync::Arc;

use lilith_mcp::{Call, Outcome, PluginTool, Scope, Spec, ToolError};
use lilith_sdk::caps::Ctx;
use lilith_sdk::{McpTool, MigrationSrc, Plugin};
use lilith_vault::SecretHandle;
use serde_json::json;

use super::notes;

pub const MAIL: &str = r#"
id = "nocturne-mail"
name = "Nocturne Mail"
version = "0.1.0"
api = "1.0"
kind = "feature"
capabilities = ["store:own", "mcp:tools", "mail:send", "storage:mail"]
budget = { unit = "usd", default_cap = 0 }
[egress]
"mail:send" = ["api.mail.example"]
"#;

/// A fixture plugin: manifest, one migration, declared tool names.
pub struct Fixture(
    pub &'static str,
    pub &'static str,
    pub &'static [&'static str],
);

impl Plugin for Fixture {
    fn manifest(&self) -> &'static str {
        self.0
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: self.1,
        }]
    }
    fn mcp_tools(&self) -> Vec<McpTool> {
        let d = |n: &&str| McpTool {
            name: n.to_string(),
            description: n.to_string(),
        };
        self.2.iter().map(d).collect()
    }
}

/// A notes tool that runs `sql` through its `Ctx` (`write` = mutating, via execute).
pub struct CtxTool {
    pub name: &'static str,
    pub sql: &'static str,
    pub write: bool,
}

impl PluginTool<SecretHandle> for CtxTool {
    fn plugin(&self) -> &str {
        notes::ID
    }
    fn spec(&self) -> Spec {
        Spec {
            name: self.name.into(),
            description: "Nocturne notes fixture tool.".into(),
            scope: Scope::ContentEdit,
            caps: vec!["store:own".into()],
            mutating: self.write,
            input: json!({"type": "object", "properties": {}}),
        }
    }
    fn call(&self, ctx: &Ctx<'_, SecretHandle>, _c: &Call<'_>) -> Result<Outcome, ToolError> {
        let n = match self.write {
            true => ctx.execute(self.sql, &[])?,
            false => ctx.all::<(i64,)>(self.sql, &[])?.len(),
        };
        Ok(Outcome::Done(json!({ "rows": n })))
    }
}

pub fn handlers() -> Vec<Arc<dyn PluginTool<SecretHandle>>> {
    vec![
        Arc::new(CtxTool {
            name: "notes.add",
            sql: "INSERT INTO nocturne_notes_items (body) VALUES ('from ctx')",
            write: true,
        }),
        Arc::new(CtxTool {
            name: "notes.peek",
            sql: "SELECT id FROM nocturne_mail_items",
            write: false,
        }),
    ]
}
