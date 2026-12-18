//! MCP host wiring (card X12-01b): the kernel side of `lilith-mcp`.
//!
//! - [`KernelAudit`]: every `tools/call` becomes one hash-chained `audit::append` row
//!   (`mcp.call`: token, tool, scope, dry-run, outcome; never arguments).
//! - [`bind_plugin_tools`]: plugin tools run through `Plugins::scoped` -> `caps::Ctx`
//!   bound to the call's transaction (own tables and grants only; dry runs still roll
//!   back). Capability denials queue and land in the audit log after the transaction.
//! - [`http::router`]: one `POST /mcp` route speaking the same `Server::handle` core,
//!   Bearer agent token only, mounted behind the kernel http shell (no new listener).
//! - [`Guard`]: per-token budget and bounded `mcp.refused` summaries (SEC-M M2).
//! - [`RegistryCache`]: one registry per plugin-state generation (SEC-ML M11).

mod audit;
mod cache;
mod guard;
pub mod http;
mod plugin;
mod reply;

pub use audit::{KernelAudit, ACTION};
pub use cache::{generation, RegistryCache};
pub use guard::{Guard, MAX_KEYS, REFUSED_ACTION, WINDOW_MS};
pub use plugin::{bind_plugin_tools, BindError};
