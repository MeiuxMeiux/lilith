//! The [`Plugin`] trait and the plain descriptors it contributes. Every hook defaults to
//! "nothing", so a plugin implements only what it offers.

use std::fmt;
use std::sync::Arc;

#[cfg(feature = "http")]
use axum::Router;

/// One migration's source; the registry wraps it in `lilith_store::migrate::Migration`
/// under the plugin's own id, lints it (additive only) and checks table ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationSrc {
    pub version: u32,
    pub sql: &'static str,
}

/// An admin panel page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    pub id: String,
    pub title: String,
}

/// A section/block type for the block model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: String,
    pub title: String,
}

/// An MCP tool descriptor. Every tool supports dry-run (PLAN: MCP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpTool {
    pub name: String,
    pub description: String,
}

/// A `lilith <plugin> <name>` subcommand descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliCommand {
    pub name: String,
    pub about: String,
}

/// An in-process event: the kernel runs a `Bus<Event>` (K1-04) for plugins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub topic: String,
    pub payload: String,
}

type JobFn = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;
type EventFn = Arc<dyn Fn(&Event) + Send + Sync>;

/// Handles one durable job kind (K1-04). Kinds must start with `<plugin id>.`.
/// The function gets the job payload; `Err(text)` becomes the job's `last_error`.
#[derive(Clone)]
pub struct JobHandler {
    pub kind: String,
    pub run: JobFn,
}

impl JobHandler {
    pub fn new(
        kind: &str,
        run: impl Fn(&str) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            kind: kind.into(),
            run: Arc::new(run),
        }
    }
}

/// Reacts to events on one topic.
#[derive(Clone)]
pub struct EventHandler {
    pub topic: String,
    pub handle: EventFn,
}

impl EventHandler {
    pub fn new(topic: &str, handle: impl Fn(&Event) + Send + Sync + 'static) -> Self {
        Self {
            topic: topic.into(),
            handle: Arc::new(handle),
        }
    }
}

impl fmt::Debug for JobHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JobHandler {{ kind: {:?} }}", self.kind)
    }
}

impl fmt::Debug for EventHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EventHandler {{ topic: {:?} }}", self.topic)
    }
}

/// A compiled (T1) plugin. Hooks are called on registration (to validate) and whenever
/// the host collects contributions; they should be cheap and side-effect free.
pub trait Plugin: Send + Sync {
    /// The `plugin.toml` text, normally `include_str!("../plugin.toml")`.
    fn manifest(&self) -> &'static str;
    /// Capabilities the code needs beyond those implied by its hooks (see the registry).
    fn required_capabilities(&self) -> Vec<String> {
        Vec::new()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        Vec::new()
    }
    /// Mounted under `/p/<id>` by the registry; the kernel wraps it in `http::with_layers`.
    #[cfg(feature = "http")]
    fn routes(&self) -> Option<Router> {
        None
    }
    fn panels(&self) -> Vec<Panel> {
        Vec::new()
    }
    /// The settings JSON schema named by the manifest's `settings`, embedded with
    /// `include_str!` (the manifest path is crate-relative, so hosts cannot read it).
    fn settings_schema(&self) -> Option<&'static str> {
        None
    }
    fn blocks(&self) -> Vec<Block> {
        Vec::new()
    }
    fn jobs(&self) -> Vec<JobHandler> {
        Vec::new()
    }
    fn events(&self) -> Vec<EventHandler> {
        Vec::new()
    }
    fn mcp_tools(&self) -> Vec<McpTool> {
        Vec::new()
    }
    fn cli(&self) -> Vec<CliCommand> {
        Vec::new()
    }
    /// Called once per enable, after migrations ran and the switch flipped (so the
    /// host can build the plugin's scoped context). Must be idempotent: it runs again on
    /// every re-enable. An `Err` turns the plugin back off and refuses the enable.
    fn on_enable(&self) -> Result<(), String> {
        Ok(())
    }
}
