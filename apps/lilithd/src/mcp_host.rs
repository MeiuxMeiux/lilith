//! W7-04e: `POST /mcp` on the kernel shell (no new listener). Bearer agent token only
//! (`lilith_kernel::mcp::http`), kernel tools plus the enabled plugins' tools bound
//! through `caps::Ctx`, every call on the audit hash chain (`KernelAudit`, no args).
//! The content tools' publish hook is the site's IndexNow observer, so an agent publish
//! queues a ping like an admin publish (silent while `site.indexnow` is off).
//! SEC-M: per-token budget + refusal summaries (`Guard`). SEC-ML M11: one registry per
//! plugin-state generation (`RegistryCache`), forked per request; a switch applies next request.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use lilith_auth::agent::{self, Agents};
use lilith_auth::webauthn::SystemClock as AuthClock;
use lilith_egress::Ledger;
use lilith_kernel::limits::{Limit, Salt, SystemClock};
use lilith_kernel::mcp::{bind_plugin_tools, http, Guard, KernelAudit, RegistryCache};
use lilith_kernel::plugins::ports::Host;
use lilith_kernel::plugins::Plugins;
use lilith_mcp::{PluginTool, Registry, Server, Zeroizing};
use lilith_sdk::Plugin;
use lilith_store::{Conn, Store};
use lilith_vault::SecretHandle;

/// Requests per client: a burst of 60, then 10 a second.
#[rustfmt::skip]
pub const LIMIT: Limit = Limit { burst: 60, per_sec: 10.0 };

/// Calls per agent token: a burst of 120, then 2 a second (120 a minute).
#[rustfmt::skip]
pub const TOKEN_BUDGET: Limit = Limit { burst: 120, per_sec: 2.0 };

/// One plugin's tool handlers.
type Handlers = Vec<Arc<dyn PluginTool<SecretHandle>>>;

/// What `POST /mcp` serves from: built once at boot, a registry per request.
#[derive(Clone)]
pub struct Mcp {
    store: Store,
    plugins: Arc<Plugins>,
    host: Arc<Host>,
    sources: Arc<Vec<Arc<dyn Plugin>>>,
    /// `(plugin id, its handlers)`; a plugin's handlers bind only while it is enabled.
    handlers: Arc<Vec<(&'static str, Handlers)>>,
    cache: Arc<RegistryCache>,
}

#[rustfmt::skip]
impl std::fmt::Debug for Mcp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Mcp") }
}

/// Inputs the host builds its own plugin `Host` from (same backends as the job host).
#[allow(missing_debug_implementations)]
pub struct HostSrc<'a>(&'a Path, Option<&'a PathBuf>, Arc<dyn Ledger>);

impl<'a> HostSrc<'a> {
    pub fn new(root: &'a Path, fixtures: Option<&'a PathBuf>, ledger: Arc<dyn Ledger>) -> Self {
        Self(root, fixtures, ledger)
    }
}

/// Bind at boot: the MCP plugin host and every plugin's tool handlers.
pub fn bind(
    store: &Store,
    src: HostSrc<'_>,
    plugins: &Arc<Plugins>,
    sources: &[Arc<dyn Plugin>],
    index: &crate::wire::Index,
) -> Result<Mcp, String> {
    let host = crate::wire::host(store, src.0, src.1, src.2)?;
    #[cfg(feature = "content")]
    let handlers = {
        let clock = lilith_plugin_content::tree::system_clock();
        let tools = lilith_plugin_content::mcp::tools(clock, Some(index.observer()));
        vec![("content", tools)]
    };
    #[cfg(not(feature = "content"))]
    let (handlers, _) = (Vec::new(), index);
    #[cfg(feature = "dantalion")] // W7-03 agent feed tools
    let handlers = crate::wire::dantalion::with_tools(handlers);
    Ok(Mcp {
        store: store.clone(),
        plugins: plugins.clone(),
        host: Arc::new(host),
        sources: Arc::new(sources.to_vec()),
        handlers: Arc::new(handlers),
        cache: Arc::new(RegistryCache::new()),
    })
}

impl Mcp {
    /// This request's registry: the cached build for the current plugin generation.
    pub fn registry(&self) -> Result<Registry, String> {
        self.cache.get(&self.store, || self.build())
    }

    /// Registries built so far (one per plugin-state generation).
    #[rustfmt::skip]
    pub fn builds(&self) -> u64 { self.cache.builds() }

    /// Kernel tools plus the tools of every enabled plugin with handlers.
    fn build(&self) -> Result<Registry, String> {
        let mut reg = Registry::kernel().map_err(|e| e.to_string())?;
        let mut tools = Vec::new();
        for (id, hs) in self.handlers.iter() {
            if self.plugins.is_enabled(id).map_err(|e| e.to_string())? {
                tools.extend(hs.iter().cloned());
            }
        }
        let (p, h, s) = (&self.plugins, &self.host, &self.sources);
        bind_plugin_tools(&mut reg, p, h, s, tools).map_err(|e| e.to_string())?;
        Ok(reg)
    }
}

/// Agent `Used` events land on the audit chain (rate-limited by `agent`).
struct Chain;

impl agent::AuditHook for Chain {
    fn record(&self, c: &Conn<'_>, e: &agent::Event) -> lilith_store::Result<()> {
        let kind = match e {
            agent::Event::Minted { .. } => "minted",
            agent::Event::Revoked { .. } => "revoked",
            agent::Event::Used { .. } => "used",
        };
        let data = serde_json::json!({ "event": format!("{e:?}") }).to_string();
        crate::audit::append_on(c, "agent", &format!("agent.{kind}"), "agent_tokens", &data)
    }
}

/// The `POST /mcp` route (merge into the routes `http::with_layers` wraps).
pub fn routes(b: &crate::Booted) -> Router {
    let mcp = b.mcp.clone();
    let agents = Agents::new(Arc::new(AuthClock));
    let make: http::MakeServer = Arc::new(move |token: Zeroizing<String>| {
        // A bind failure serves the kernel tools only (logged; never a panic).
        let reg = mcp.registry().unwrap_or_else(|e| {
            tracing::warn!(error = %e, "mcp: plugin tools not bound");
            Registry::kernel().unwrap_or_default()
        });
        let audit = Box::new(KernelAudit(mcp.store.clone()));
        let (store, ag) = (mcp.store.clone(), agents.clone());
        Server::new(reg, store, ag, Box::new(Chain), audit, token)
    });
    let limit = crate::wire::anansi::limiter(LIMIT);
    let store = b.mcp.store.clone();
    let guard = Guard::new(store, Salt::generate(), Arc::new(SystemClock), TOKEN_BUDGET);
    http::router(make, &limit, Arc::new(guard))
}
