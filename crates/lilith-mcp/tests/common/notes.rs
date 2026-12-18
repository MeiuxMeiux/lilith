//! The Nocturne notes fixture plugin: one table, one mutating MCP tool `notes.add`.

use std::sync::Arc;

use lilith_mcp::{Call, Outcome, Scope, Spec, Tool, ToolError};
use lilith_sdk::{McpTool, MigrationSrc, Plugin};
use lilith_store::Conn;
use serde_json::json;

pub const ID: &str = "nocturne-notes";
pub const V1: &str = "CREATE TABLE IF NOT EXISTS nocturne_notes_items (
    id INTEGER PRIMARY KEY, body TEXT NOT NULL);";

#[derive(Debug)]
pub struct NotesPlugin;

impl Plugin for NotesPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../fixtures/plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: V1,
        }]
    }
    fn mcp_tools(&self) -> Vec<McpTool> {
        vec![McpTool {
            name: "notes.add".into(),
            description: "Add a note.".into(),
        }]
    }
}

/// Handler for `notes.add`. `caps` lets a test try a forbidden capability.
#[derive(Debug)]
pub struct NotesAdd {
    pub caps: Vec<String>,
}

impl Default for NotesAdd {
    fn default() -> Self {
        Self {
            caps: vec!["store:write".into()],
        }
    }
}

impl Tool for NotesAdd {
    fn spec(&self) -> Spec {
        Spec {
            name: "notes.add".into(),
            description: "Add a note to the Nocturne notebook.".into(),
            scope: Scope::ContentEdit,
            caps: self.caps.clone(),
            mutating: true,
            input: json!({"type": "object", "properties": {"body": {"type": "string"}},
                          "required": ["body"]}),
        }
    }

    fn call(&self, c: &Conn<'_>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        let body = call
            .args
            .get("body")
            .and_then(|b| b.as_str())
            .ok_or_else(|| ToolError::BadArgs("body: string required".into()))?;
        c.execute(
            "INSERT INTO nocturne_notes_items (body) VALUES (?1)",
            [body],
        )?;
        let (n,): (i64,) = c.one("SELECT COUNT(*) FROM nocturne_notes_items", [])?;
        Ok(Outcome::Done(json!({ "added": true, "count": n })))
    }
}

/// An sdk registry with the notes plugin registered and enabled.
pub fn sdk() -> lilith_sdk::Registry {
    let mut r = lilith_sdk::Registry::new();
    r.register(Box::new(NotesPlugin)).unwrap();
    r.enable(ID).unwrap();
    r
}

/// The full registry: kernel tools plus the bound notes tool.
pub fn full() -> lilith_mcp::Registry {
    let mut reg = lilith_mcp::Registry::kernel().unwrap();
    reg.bind_plugins(&sdk(), vec![Arc::new(NotesAdd::default())])
        .unwrap();
    reg
}
