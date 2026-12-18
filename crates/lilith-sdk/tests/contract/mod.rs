//! The plugin contract (card P4-07). Every plugin crate runs it from its own
//! `tests/contract.rs` (via `#[path]`); the sdk runs it on the scaffold and on broken
//! fixtures. Checks, each reported by name with its reason, never by panic:
//!
//! - `manifest`: `plugin.toml` parses and validates (`Manifest::parse`, no warnings).
//! - `additive`: every migration passes the K1-03 linter (`migrate::lint`).
//! - `prefix`: every object a migration names starts with `<id>_`; job kinds `<id>.`.
//! - `register`: the full sdk registration (capabilities implied by hooks, etc.).
//! - `inert`: loaded through the kernel registry (P4-02) on a temp database, the plugin
//!   contributes no routes, jobs or events while disabled; probes answer once enabled.
#![allow(dead_code)]

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use lilith_kernel::plugins::{Caller, FileMigrator, Plugins};
use lilith_sdk::{owned, Manifest, Plugin, Registry};
use lilith_store::{migrate, Store};
use tower::ServiceExt;

/// One broken rule: `check` is the rule name above, `reason` says what and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub check: &'static str,
    pub reason: String,
}

/// Run every check on `plugin`. `probes` are route paths under `/p/<id>` (e.g.
/// `"/hello"`) that must answer when enabled and 404 when disabled. Empty = passed.
pub fn run(plugin: Arc<dyn Plugin>, probes: &[&str]) -> Vec<Failure> {
    let fail = |check, reason: String| Failure { check, reason };
    let m = match Manifest::parse(plugin.manifest()) {
        Ok((m, w)) if w.is_empty() => m,
        Ok((_, w)) => return w.iter().map(|w| fail("manifest", w.to_string())).collect(),
        Err(e) => return vec![fail("manifest", e.to_string())],
    };
    let (prefix, kind) = (m.table_prefix(), format!("{}.", m.id));
    let mut out = Vec::new();
    for src in plugin.migrations() {
        let v = src.version;
        if let Err(r) = migrate::lint::check(src.sql) {
            out.push(fail("additive", format!("migration v{v}: {r}")));
        }
        if let Err(r) = owned::check(src.sql, &prefix) {
            out.push(fail("prefix", format!("migration v{v}: {r}")));
        }
    }
    for j in plugin.jobs().iter().filter(|j| !j.kind.starts_with(&kind)) {
        let reason = format!("job kind {:?} must start with {kind:?}", j.kind);
        out.push(fail("prefix", reason));
    }
    if !out.is_empty() {
        return out;
    }
    if let Err(e) = Registry::new().register(Box::new(Shared(plugin.clone()))) {
        return vec![fail("register", e.to_string())];
    }
    inert(plugin, &m.id, probes)
        .err()
        .map(|r| fail("inert", r))
        .into_iter()
        .collect()
}

/// Disabled (fresh, then after enable + disable): zero jobs, events and routes.
fn inert(plugin: Arc<dyn Plugin>, id: &str, probes: &[&str]) -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let db = dir.path().join("contract.sqlite3");
    let store = Store::open(&db).map_err(|e| e.to_string())?;
    let migrator = Box::new(FileMigrator(db.clone()));
    let (ps, _) = Plugins::load(store, migrator, vec![plugin]).map_err(|e| e.to_string())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|e| e.to_string())?;
    let status = |path: &str| {
        let req = Request::get(format!("/p/{id}{path}")).body(Body::empty());
        let mut req = req.map_err(|e| e.to_string())?;
        // BETA-PL-05: probe as a signed-in caller so "not 404" still proves a real route.
        req.extensions_mut().insert(Caller { csrf_ok: true });
        let res = rt.block_on(ps.router().oneshot(req));
        Ok::<_, String>(res.map_err(|e| e.to_string())?.status())
    };
    let disabled = |when: &str| -> Result<(), String> {
        let jobs = ps.jobs().map_err(|e| e.to_string())?.len();
        let events = ps.events().map_err(|e| e.to_string())?.len();
        if jobs + events > 0 {
            return Err(format!("{when}: {jobs} job(s), {events} event handler(s)"));
        }
        for p in probes {
            let s = status(p)?;
            if s != StatusCode::NOT_FOUND {
                return Err(format!("{when}: route {p} answered {s}, want 404"));
            }
        }
        Ok(())
    };
    disabled("disabled after load")?;
    ps.enable(id).map_err(|e| format!("enable: {e}"))?;
    for p in probes {
        if status(p)? == StatusCode::NOT_FOUND {
            return Err(format!("probe {p} is 404 while enabled (not a real route)"));
        }
    }
    ps.disable(id).map_err(|e| format!("disable: {e}"))?;
    disabled("disabled after enable")
}

/// Lends an `Arc` plugin to a registry that wants a `Box`.
struct Shared(Arc<dyn Plugin>);

impl Plugin for Shared {
    fn manifest(&self) -> &'static str {
        self.0.manifest()
    }
    fn required_capabilities(&self) -> Vec<String> {
        self.0.required_capabilities()
    }
    fn migrations(&self) -> Vec<lilith_sdk::MigrationSrc> {
        self.0.migrations()
    }
    fn routes(&self) -> Option<axum::Router> {
        self.0.routes()
    }
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        self.0.panels()
    }
    fn blocks(&self) -> Vec<lilith_sdk::Block> {
        self.0.blocks()
    }
    fn jobs(&self) -> Vec<lilith_sdk::JobHandler> {
        self.0.jobs()
    }
    fn events(&self) -> Vec<lilith_sdk::EventHandler> {
        self.0.events()
    }
    fn mcp_tools(&self) -> Vec<lilith_sdk::McpTool> {
        self.0.mcp_tools()
    }
    fn cli(&self) -> Vec<lilith_sdk::CliCommand> {
        self.0.cli()
    }
}
