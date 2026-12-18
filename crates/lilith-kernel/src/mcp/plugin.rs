//! Plugin tools behind `caps::Ctx`: the handler gets its plugin's scoped context bound
//! to the server's transaction, never the raw connection.

use std::sync::Arc;

use lilith_mcp::{
    cap_granted, Call, Outcome, PluginTool, RegError, Registry, Spec, Tool, ToolError,
};
use lilith_sdk::caps::{AuditSink, Deferred, Intent, Intents};
use lilith_sdk::{Manifest, Plugin};
use lilith_store::Conn;
use lilith_vault::SecretHandle;

use crate::plugins::ports::Host;
use crate::plugins::{CtxError, Plugins};

/// Why plugin tools were not bound.
#[derive(Debug, thiserror::Error)]
pub enum BindError {
    #[error(transparent)]
    Reg(#[from] RegError),
    #[error("plugin state: {0}")]
    Plugins(#[from] crate::plugins::Error),
    #[error("plugin manifest: {0}")]
    Manifest(String),
    /// The handler names a plugin other than the one whose manifest declares the tool.
    #[error("tool {tool}: handler claims plugin {claimed}, declared by {declared}")]
    WrongPlugin {
        tool: String,
        claimed: String,
        declared: String,
    },
    /// The tool's `Spec.caps` names a capability its plugin's manifest does not grant.
    #[error("tool {tool}: capability {cap} not granted to plugin {plugin}")]
    CapNotGranted {
        tool: String,
        plugin: String,
        cap: String,
    },
}

/// Bind `handlers` for the tools the enabled plugins among `sources` declare (1:1, as
/// `Registry::bind_plugins`), each wrapped so it runs on its plugin's bound `Ctx`.
/// `sources` are the plugins given to `Plugins::load`.
pub fn bind_plugin_tools(
    reg: &mut Registry,
    plugins: &Arc<Plugins>,
    host: &Arc<Host>,
    sources: &[Arc<dyn Plugin>],
    handlers: Vec<Arc<dyn PluginTool<SecretHandle>>>,
) -> Result<(), BindError> {
    let mut declared: Vec<(String, String)> = Vec::new();
    let mut grants: Vec<(String, Vec<String>)> = Vec::new();
    for p in sources {
        let (m, _) =
            Manifest::parse(p.manifest()).map_err(|e| BindError::Manifest(e.to_string()))?;
        if plugins.is_enabled(&m.id)? {
            declared.extend(p.mcp_tools().into_iter().map(|t| (t.name, m.id.clone())));
            grants.push((m.id, m.capabilities));
        }
    }
    for h in &handlers {
        let (spec, plugin) = (h.spec(), h.plugin().to_string());
        if let Some((_, by)) = declared
            .iter()
            .find(|(n, by)| *n == spec.name && *by != plugin)
        {
            #[rustfmt::skip]
            return Err(BindError::WrongPlugin { tool: spec.name, claimed: plugin, declared: by.clone() });
        }
        // Handlers of a plugin not enabled fall through to `Undeclared` below.
        let held = grants.iter().find(|g| g.0 == plugin).map(|g| &g.1[..]);
        if let Some(cap) = held.and_then(|h| spec.caps.iter().find(|c| !cap_granted(c, h))) {
            #[rustfmt::skip]
            return Err(BindError::CapNotGranted { tool: spec.name, plugin, cap: cap.clone() });
        }
    }
    let names: Vec<String> = declared.into_iter().map(|d| d.0).collect();
    let wrapped = handlers
        .into_iter()
        .map(|tool| {
            #[rustfmt::skip]
            let b = Bound { tool, plugins: plugins.clone(), host: host.clone(), deferred: Deferred::new(), intents: Intents::new() };
            Arc::new(b) as Arc<dyn Tool>
        })
        .collect();
    Ok(reg.bind_declared(&names, wrapped)?)
}

/// One plugin tool plus what it needs to get its context each call.
struct Bound {
    tool: Arc<dyn PluginTool<SecretHandle>>,
    plugins: Arc<Plugins>,
    host: Arc<Host>,
    /// Denials raised inside the call's transaction; flushed in `after_tx`.
    deferred: Deferred,
    /// Egress/bucket calls a dry run would have made; drained by `dry_intents`.
    intents: Intents,
}

impl Tool for Bound {
    fn spec(&self) -> Spec {
        self.tool.spec()
    }

    fn call(&self, c: &Conn<'_>, call: &Call<'_>) -> Result<Outcome, ToolError> {
        let id = self.tool.plugin();
        let scoped = self.plugins.scoped(id, &self.host).map_err(|e| match e {
            // Disabled means inert: the tool refuses without touching anything.
            CtxError::Disabled(p) => ToolError::Refused(format!("plugin {p} is disabled")),
            other => ToolError::Refused(other.to_string()),
        })?;
        let ctx = scoped.ctx();
        let bound = ctx.bound(c, &self.deferred);
        match call.dry_run {
            // Dry run: inert egress and bucket ports (record, refuse, never send).
            true => self.tool.call(&bound.dry(&self.intents), call),
            false => self.tool.call(&bound, call),
        }
    }

    fn after_tx(&self, dry_run: bool) -> Result<(), String> {
        if !dry_run {
            self.tool.after_tx();
        }
        let sink: &dyn AuditSink = &self.host.audit;
        self.deferred.flush(sink).map(|_| ())
    }

    fn dry_intents(&self) -> Vec<Intent> {
        self.intents.take()
    }

    /// Fresh denial and intent queues per request: a cached registry is shared.
    fn fork(&self) -> Option<Arc<dyn Tool>> {
        #[rustfmt::skip]
        let b = Bound { tool: self.tool.clone(), plugins: self.plugins.clone(), host: self.host.clone(), deferred: Deferred::new(), intents: Intents::new() };
        Some(Arc::new(b))
    }
}
