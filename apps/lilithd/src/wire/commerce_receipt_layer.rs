//! The receipts layer: commerce's plugin with every route followed by one relay pass
//! after a successful write.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::middleware::{from_fn, Next};
use axum::response::Response;
use lilith_sdk::{
    Block, CliCommand, EventHandler, JobHandler, McpTool, MigrationSrc, Panel, Plugin,
};

use super::{Receipts, Relayed};

/// `inner` with a layer that runs one relay pass after every successful commerce write
/// (off the async runtime; a failure is logged and never changes the response).
pub fn wrap(inner: Arc<dyn Plugin>, rx: Arc<Receipts>) -> Arc<dyn Plugin> {
    Arc::new(WithReceipts { inner, rx })
}

struct WithReceipts {
    inner: Arc<dyn Plugin>,
    rx: Arc<Receipts>,
}

#[rustfmt::skip] // one-line delegations
impl Plugin for WithReceipts {
    fn manifest(&self) -> &'static str { self.inner.manifest() }
    fn required_capabilities(&self) -> Vec<String> { self.inner.required_capabilities() }
    fn migrations(&self) -> Vec<MigrationSrc> { self.inner.migrations() }
    fn panels(&self) -> Vec<Panel> { self.inner.panels() }
    fn settings_schema(&self) -> Option<&'static str> { self.inner.settings_schema() }
    fn blocks(&self) -> Vec<Block> { self.inner.blocks() }
    fn jobs(&self) -> Vec<JobHandler> { self.inner.jobs() }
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

async fn after_write(rx: Arc<Receipts>, req: Request, next: Next) -> Response {
    let write = !matches!(*req.method(), Method::GET | Method::HEAD);
    let res = next.run(req).await;
    if write && res.status().is_success() {
        let r = tokio::task::spawn_blocking(move || rx.relay(crate::wire::now_ms())).await;
        match r {
            Ok(Ok(n)) if n != Relayed::default() => tracing::info!(?n, "commerce receipts"),
            Ok(Err(e)) => tracing::warn!(error = %e, "commerce receipts not relayed"),
            Err(e) => tracing::warn!(error = %e, "commerce receipts relay panicked"),
            _ => {}
        }
    }
    res
}
