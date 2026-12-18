//! lilith-mcp: MCP server for scoped agent tokens (cards X12-01a/b; the HTTP transport lives in the kernel
//! (`lilith_kernel::mcp::http`) and speaks the same [`Server::handle`] core).
//!
//! - Hand-rolled JSON-RPC 2.0 over stdio ([`stdio::serve`]): `initialize`, `ping`,
//!   `tools/list`, `tools/call`. One message per line, lines capped at [`rpc::MAX_LINE`];
//!   malformed input or an oversized line gets an error response, never a panic.
//! - [`Registry`]: kernel tools ([`kernel::tools`]) plus plugin tools bound to the sdk
//!   descriptors of enabled plugins. A tool naming a forbidden capability ([`FORBIDDEN_CAPS`]:
//!   secrets, passkeys, budgets, vault, ledger, auth) is refused at registration.
//! - Every request is authenticated by an A2-08 agent token, verified live (revoked,
//!   expired, scope granted, minter still holds the permission). A tool is listed and
//!   callable only if the token's scope covers its [`Scope`]; otherwise it does not exist.
//! - Every tool takes `dry_run: bool`. A dry run executes inside a write transaction that
//!   is always rolled back, so it changes nothing whatever the tool does; read-only tools
//!   run in a read transaction. Results are structured JSON; a tool that needs a person
//!   returns `{needs_human: true, instruction}`.
//! - Every call is recorded through [`Audit`]: token id, tool, scope, dry-run, outcome.
//!   Arguments are never recorded (they could hold secrets).

mod checks;
pub mod kernel;
mod registry;
pub mod rpc;
mod server;
pub mod stdio;
mod tool;

pub use checks::{cap_granted, forbidden_cap, write_class, FORBIDDEN_CAPS};
pub use lilith_auth::agent::{from_auth_header, Agents, AuditHook, Principal, Scope};
pub use registry::{RegError, Registry};
pub use server::{Audit, Entry, NoAudit, Server};
pub use tool::{Call, Intent, Outcome, PluginTool, Spec, Tool, ToolError};
pub use zeroize::Zeroizing;
