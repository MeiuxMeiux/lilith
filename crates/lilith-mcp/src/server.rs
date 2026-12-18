//! The MCP server: one agent token, one registry, one store. Transport-agnostic.

mod call;
mod fail;
mod gate;
mod list;
mod run;

use std::collections::BTreeMap;
use std::sync::Mutex;

use lilith_auth::agent::{Agents, AuditHook, Scope};
use lilith_store::{Conn, Store, Ulid};
use serde_json::json;
use zeroize::Zeroizing;

use crate::rpc::{self, RpcError};
use crate::Registry;
use gate::Gate;

/// MCP protocol revision this server speaks.
pub const PROTOCOL: &str = "2025-06-18";

/// One audited call. Never holds arguments or the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The token's id once verified; `None` when the token was refused.
    pub token: Option<Ulid>,
    pub tool: String,
    pub scope: Option<Scope>,
    pub dry_run: bool,
    /// `ok`, `needs_human`, `tool_error`, `hidden` or `unauthorized`.
    pub outcome: &'static str,
    /// The transport's request id, when it has one.
    pub request: Option<String>,
    /// Salted hash of the client IP (hex), never the IP itself.
    pub ip: Option<String>,
}

/// Receives every `tools/call`. The host wires it to the kernel audit log.
pub trait Audit {
    fn record(&self, e: &Entry) -> Result<(), String>;
    /// Record `e` on `c`, the call's open write transaction, so the row commits with
    /// the tool's effect or not at all. Store-backed audits must override this (the
    /// default calls [`Audit::record`], which would wait on the write lock).
    fn record_on(&self, c: &Conn<'_>, e: &Entry) -> Result<(), String> {
        let _ = c;
        self.record(e)
    }
    /// The detail behind an internal error, keyed by the request id the agent got
    /// (SEC-ML M9: the agent sees only `internal`). Hosts send it to tracing.
    fn internal(&self, request: &str, detail: &str) {
        eprintln!("lilith-mcp: internal error, request {request}: {detail}");
    }
}

/// Drops entries (tools that cannot audit must not exist in production; tests only).
#[derive(Debug)]
pub struct NoAudit;

impl Audit for NoAudit {
    fn record(&self, _e: &Entry) -> Result<(), String> {
        Ok(())
    }
}

/// A server bound to one presented agent token (checked live on every request).
pub struct Server {
    reg: Registry,
    store: Store,
    agents: Agents,
    hook: Box<dyn AuditHook>,
    audit: Box<dyn Audit>,
    token: Zeroizing<String>,
    /// `(request id, ip hash)` copied onto every [`Entry`].
    origin: (Option<String>, Option<String>),
    /// This request's verified scopes (cleared after each `handle`).
    gates: Mutex<BTreeMap<Scope, Gate>>,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("tools", &self.reg)
            .finish_non_exhaustive()
    }
}

impl Server {
    pub fn new(
        reg: Registry,
        store: Store,
        agents: Agents,
        hook: Box<dyn AuditHook>,
        audit: Box<dyn Audit>,
        token: Zeroizing<String>,
    ) -> Self {
        #[rustfmt::skip]
        return Self { reg, store, agents, hook, audit, token, origin: (None, None), gates: Mutex::default() };
    }

    /// Stamp every audit entry with the transport's request id and client IP hash.
    pub fn with_origin(mut self, request: Option<String>, ip: Option<String>) -> Self {
        self.origin = (request, ip);
        self
    }

    /// Handle one line; `None` for notifications. Never panics on input.
    pub fn handle(&self, line: &str) -> Option<String> {
        let req = match rpc::parse(line) {
            Ok(r) => r,
            Err(e) => {
                self.reset();
                return Some(rpc::err(&e));
            }
        };
        let Some(id) = req.id.clone() else {
            self.reset();
            return None;
        };
        let out = self.guarded(|| match req.method.as_str() {
            "initialize" => Ok(json!({
                "protocolVersion": PROTOCOL,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "lilith-mcp", "version": env!("CARGO_PKG_VERSION")}
            })),
            "ping" => Ok(json!({})),
            "tools/list" => self.list(),
            "tools/call" => self.call(req.params),
            _ => Err((rpc::METHOD_NOT_FOUND, "method not found".into())),
        });
        self.reset();
        Some(match out {
            Ok(v) => rpc::ok(id, v),
            Err((rpc::INTERNAL, detail)) => self.internal(id, &detail),
            Err((code, msg)) => rpc::err(&RpcError::new(id, code, msg)),
        })
    }
}
