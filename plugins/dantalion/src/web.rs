//! Routes under `/p/dantalion` (W7-02), mounted through the host's kernel gate: disabled
//! = 404, rows kept. Every route but `/ping` needs a session and `dantalion.view`;
//! writes (entities, labels, a labelling pass) need `dantalion.label` and CSRF. A
//! browser (Accept `text/html`) gets the no-JS pages of [`crate::html`]; else JSON.

use std::sync::Arc;

use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

use crate::settings::{parse, Settings};
use crate::{Archive, DantalionPlugin};

/// Read the archive, browse, search, entity pages and reports.
pub const VIEW: &str = "dantalion.view";
/// Add entities, label items, run a labelling pass.
pub const LABEL: &str = "dantalion.label";

/// The signed-in caller, resolved by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
}

/// Host services for the routes; the plugin never reads sessions or the settings table.
pub trait Host: Send + Sync {
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    fn can(&self, member: &str, perm: &str) -> bool;
    /// The newest saved settings JSON, read on every request.
    fn settings(&self) -> Option<String>;
    /// W7-03: the token id of a valid bearer agent token holding scope
    /// `dantalion.ingest` (verified live by the host), else `None`.
    fn agent(&self, _head: &HeaderMap) -> Option<String> {
        None
    }
}

/// Route state.
#[derive(Clone)]
pub(crate) struct St {
    pub archive: Archive,
    pub host: Arc<dyn Host>,
}

impl St {
    pub fn settings(&self) -> Settings {
        parse(self.host.settings().as_deref())
    }

    /// The caller holding `perm` (writes: and a good CSRF token), else the refusal.
    pub fn gate(&self, head: &HeaderMap, perm: &str) -> Result<Caller, Box<Response>> {
        self.gate_as(head, perm, perm == VIEW)
    }

    /// [`St::gate`] with the CSRF need explicit (`read` = a GET that needs no token).
    pub fn gate_as(
        &self,
        head: &HeaderMap,
        perm: &str,
        read: bool,
    ) -> Result<Caller, Box<Response>> {
        let who = self
            .host
            .who(head)
            .ok_or_else(|| Box::new(StatusCode::UNAUTHORIZED.into_response()))?;
        let csrf = read || who.csrf_ok;
        if !csrf || !self.host.can(&who.id, perm) {
            return Err(Box::new(StatusCode::FORBIDDEN.into_response()));
        }
        Ok(who)
    }
}

pub(crate) use crate::reply::{error, failed, js, typed, wants_html};

/// The plugin with its routes wired over the host's walled store and services.
#[derive(Clone)]
pub struct DantalionWeb {
    st: St,
    step: Option<StepFn>,
}

/// The host's worker tick (sources need host ports, so the host builds it).
pub type StepFn = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// The recurring job kind the host enqueues every minute.
pub const STEP_JOB: &str = "dantalion.step";

impl DantalionWeb {
    pub fn new(archive: Archive, host: Arc<dyn Host>) -> Self {
        let st = St { archive, host };
        Self { st, step: None }
    }

    /// Handle [`STEP_JOB`] with `f` (one tick of archive fetching).
    pub fn with_step(mut self, f: StepFn) -> Self {
        self.step = Some(f);
        self
    }
}

impl std::fmt::Debug for DantalionWeb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DantalionWeb").finish_non_exhaustive()
    }
}

impl Plugin for DantalionWeb {
    fn manifest(&self) -> &'static str {
        DantalionPlugin.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        DantalionPlugin.migrations()
    }
    fn settings_schema(&self) -> Option<&'static str> {
        DantalionPlugin.settings_schema()
    }
    fn jobs(&self) -> Vec<lilith_sdk::JobHandler> {
        let Some(f) = self.step.clone() else {
            return vec![];
        };
        vec![lilith_sdk::JobHandler::new(STEP_JOB, move |_| f())]
    }
    fn mcp_tools(&self) -> Vec<lilith_sdk::McpTool> {
        crate::mcp::descriptors()
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new()
            .route("/ping", get(|| async { "dantalion ok" }))
            .route("/style.css", get(|| async { crate::html::css() }))
            .merge(crate::web_browse::router(self.st.clone()))
            .merge(crate::web_entity::router(self.st.clone()))
            .merge(crate::web_write::router(self.st.clone()))
            .merge(crate::web_agent::router(self.st.clone()));
        Some(r)
    }
}
