//! The accept layer: intake's plugin with every route followed by one relay pass after
//! a successful write (same shape as the commerce receipts layer).

use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::middleware::{from_fn, Next};
use axum::response::Response;
use lilith_sdk::{
    Block, CliCommand, EventHandler, JobHandler, McpTool, MigrationSrc, Panel, Plugin,
};

use super::{Accepts, Relayed};

/// `inner` with a layer that runs one relay pass after every successful intake write
/// (off the async runtime; a failure is logged and never changes the response).
pub fn wrap(inner: Arc<dyn Plugin>, rx: Arc<Accepts>) -> Arc<dyn Plugin> {
    Arc::new(WithAccepts { inner, rx })
}

struct WithAccepts {
    inner: Arc<dyn Plugin>,
    rx: Arc<Accepts>,
}

#[rustfmt::skip] // one-line delegations
impl Plugin for WithAccepts {
    fn manifest(&self) -> &'static str { self.inner.manifest() }
    fn required_capabilities(&self) -> Vec<String> { self.inner.required_capabilities() }
    fn migrations(&self) -> Vec<MigrationSrc> { self.inner.migrations() }
    fn panels(&self) -> Vec<Panel> { self.inner.panels() }
    fn settings_schema(&self) -> Option<&'static str> { self.inner.settings_schema() }
    fn blocks(&self) -> Vec<Block> { self.inner.blocks() }
    fn jobs(&self) -> Vec<JobHandler> { with_tick(self.inner.jobs(), &self.rx) }
    fn events(&self) -> Vec<EventHandler> { self.inner.events() }
    fn mcp_tools(&self) -> Vec<McpTool> { self.inner.mcp_tools() }
    fn cli(&self) -> Vec<CliCommand> { self.inner.cli() }
    fn on_enable(&self) -> Result<(), String> { self.inner.on_enable() }
    fn routes(&self) -> Option<axum::Router> {
        let rx = self.rx.clone();
        let layer = from_fn(move |req: Request, next: Next| after_write(rx.clone(), req, next));
        self.inner.routes().map(|r| r.layer(layer))
    }
}

/// `jobs` plus BK-11's [`crate::wire::intake::tick`] on the real clock.
fn with_tick(mut jobs: Vec<JobHandler>, rx: &Arc<Accepts>) -> Vec<JobHandler> {
    let rx = rx.clone();
    jobs.push(JobHandler::new(crate::wire::intake::tick::JOB, move |_| {
        let clock = Arc::new(crate::wire::now_ms);
        let t = crate::wire::intake::tick::run(&rx.store, &rx.wiring, clock)?;
        if t != crate::wire::intake::tick::Ticked::default() {
            tracing::info!(?t, "intake tick");
        }
        Ok(())
    }));
    jobs
}

async fn after_write(rx: Arc<Accepts>, req: Request, next: Next) -> Response {
    let write = !matches!(*req.method(), Method::GET | Method::HEAD);
    let res = next.run(req).await;
    if write && res.status().is_success() {
        let r = tokio::task::spawn_blocking(move || rx.relay(crate::wire::now_ms())).await;
        match r {
            Ok(Ok(n)) if n != Relayed::default() => tracing::info!(?n, "intake accepts"),
            Ok(Err(e)) => tracing::warn!(error = %e, "intake accepts not relayed"),
            Err(e) => tracing::warn!(error = %e, "intake accepts relay panicked"),
            _ => {}
        }
    }
    res
}
