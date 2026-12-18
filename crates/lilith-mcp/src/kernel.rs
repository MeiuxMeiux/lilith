//! Kernel tools. Plugins add theirs through [`crate::Registry::bind_plugins`].

use std::sync::Arc;

use lilith_auth::agent::Scope;
use lilith_store::Conn;
use serde_json::{json, Value};

use crate::tool::{arg_str, Call, Outcome, Spec, Tool, ToolError};

/// Every kernel tool.
pub fn tools() -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(UsersList), Arc::new(HumanRequest)]
}

/// `users.list`: id, display name and role of live users (no contact data).
#[derive(Debug)]
pub struct UsersList;

impl Tool for UsersList {
    fn spec(&self) -> Spec {
        Spec {
            name: "users.list".into(),
            description: "List live users: id, display name, role (at most 200).".into(),
            scope: Scope::UsersView,
            caps: vec!["store:read".into()],
            mutating: false,
            input: json!({"type": "object", "properties": {}}),
        }
    }

    fn call(&self, c: &Conn<'_>, _call: &Call<'_>) -> Result<Outcome, ToolError> {
        let rows: Vec<(String, String, String)> = c.all(
            "SELECT id, display_name, role FROM users WHERE deleted_at IS NULL
             ORDER BY created_at, id LIMIT 200",
            [],
        )?;
        let users: Vec<Value> = rows
            .into_iter()
            .map(|(id, name, role)| json!({"id": id, "display_name": name, "role": role}))
            .collect();
        Ok(Outcome::Done(json!({ "users": users })))
    }
}

/// Topics an agent may hand to a person, with the instruction it gets back.
pub const HUMAN_TOPICS: &[(&str, &str)] = &[
    (
        "secret",
        "Ask the owner to sign in with a passkey and enter the key in Admin > Vault. \
         Agents never see, read or handle keys.",
    ),
    (
        "passkey",
        "Ask the account holder to add or remove the passkey in Admin > Devices \
         (step-up required). Agents cannot manage passkeys.",
    ),
    (
        "budget",
        "Ask the owner to review the cap in Admin > Budgets. Agents cannot raise caps.",
    ),
    (
        "deploy",
        "Ask the keeper to run the deploy; agents do not touch servers or DNS.",
    ),
];

/// `human.request`: route a keeper-only action to a person. Always needs a human.
#[derive(Debug)]
pub struct HumanRequest;

impl Tool for HumanRequest {
    fn spec(&self) -> Spec {
        let topics: Vec<&str> = HUMAN_TOPICS.iter().map(|t| t.0).collect();
        Spec {
            name: "human.request".into(),
            description: "Get the instruction for an action only a person may take.".into(),
            scope: Scope::ContentView,
            caps: vec![],
            mutating: false,
            input: json!({
                "type": "object",
                "properties": {"topic": {"type": "string", "enum": topics}},
                "required": ["topic"]
            }),
        }
    }

    fn call(&self, _c: &Conn<'_>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        let topic = arg_str(call, "topic")?;
        HUMAN_TOPICS
            .iter()
            .find(|t| t.0 == topic)
            .map(|t| Outcome::NeedsHuman(t.1.into()))
            .ok_or_else(|| ToolError::BadArgs(format!("topic: unknown {topic:?}")))
    }
}
