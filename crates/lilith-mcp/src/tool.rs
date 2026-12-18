//! The tool contract: a static [`Spec`] plus a call that sees one transaction
//! (kernel tools: the guarded `Conn`; plugin tools: a bound `caps::Ctx`).

use lilith_auth::agent::{Principal, Scope};
pub use lilith_sdk::caps::Intent;
use lilith_sdk::caps::{CapError, Ctx};
use lilith_store::Conn;
use serde_json::Value;

/// What a tool is and what it needs. Checked by the registry, shown in `tools/list`.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// `[a-z0-9._-]`, 1 to 64 characters, unique across the registry.
    pub name: String,
    pub description: String,
    /// The one agent scope a token must hold to see or call this tool.
    pub scope: Scope,
    /// Capabilities the tool exercises (`store:read`, `store:write`, ...). Any name in
    /// [`crate::FORBIDDEN_CAPS`] is refused at registration.
    pub caps: Vec<String>,
    /// Writes when not a dry run. Read-only tools run in a read transaction.
    pub mutating: bool,
    /// JSON Schema (object) for the arguments; the server adds `dry_run`.
    pub input: Value,
}

/// One invocation, as the tool sees it. `args` never contains `dry_run`.
#[derive(Debug)]
pub struct Call<'a> {
    pub principal: &'a Principal,
    pub args: &'a serde_json::Map<String, Value>,
    /// Informational: the transaction is rolled back regardless.
    pub dry_run: bool,
}

/// A tool's structured result.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done(Value),
    /// Something only a person may do; the instruction says what and where.
    NeedsHuman(String),
}

/// A tool's refusal. Rolls back the call's transaction.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("bad arguments: {0}")]
    BadArgs(String),
    #[error("refused: {0}")]
    Refused(String),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

/// A tool, registered once at startup (kernel or plugin code; no dynamic loading).
pub trait Tool: Send + Sync {
    fn spec(&self) -> Spec;
    /// Run on `c`, inside the call's transaction (read-only for non-mutating tools).
    fn call(&self, c: &Conn<'_>, call: &Call<'_>) -> Result<Outcome, ToolError>;
    /// Runs once the call's transaction has closed (committed or rolled back). Hosts
    /// flush work that must outlive a rollback here (plugin capability denials); on a
    /// dry run nothing post-commit may run. An error turns the reply into an internal error.
    fn after_tx(&self, dry_run: bool) -> Result<(), String> {
        let _ = dry_run;
        Ok(())
    }
    /// Dry runs only: the egress/bucket calls the tool would have made (`caps::Intent`),
    /// drained once per call and returned to the agent as `intents`.
    fn dry_intents(&self) -> Vec<Intent> {
        Vec::new()
    }
    /// A fresh instance for one request when the tool keeps per-call state (queued
    /// denials, dry-run intents); `None` shares this one ([`crate::Registry::fork`]).
    fn fork(&self) -> Option<std::sync::Arc<dyn Tool>> {
        None
    }
}

/// A plugin's tool. It never sees a connection: the host hands it the plugin's
/// capability context (`Plugins::scoped`, own tables and grants only), bound to the
/// call's transaction, so dry runs still roll back whatever it does.
pub trait PluginTool<H>: Send + Sync {
    /// The plugin id whose manifest declares this tool.
    fn plugin(&self) -> &str;
    fn spec(&self) -> Spec;
    fn call(&self, ctx: &Ctx<'_, H>, call: &Call<'_>) -> Result<Outcome, ToolError>;
    /// Runs once per non-dry-run call after its transaction closed (committed or rolled
    /// back); the plugin's own post-commit work (publish observers). Never on a dry run.
    fn after_tx(&self) {}
}

impl From<CapError> for ToolError {
    fn from(e: CapError) -> Self {
        match e {
            CapError::Store(s) => ToolError::Store(s),
            other => ToolError::Refused(other.to_string()),
        }
    }
}

/// Read a required string argument.
pub(crate) fn arg_str<'a>(call: &'a Call<'_>, key: &str) -> Result<&'a str, ToolError> {
    call.args
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::BadArgs(format!("{key}: string required")))
}
