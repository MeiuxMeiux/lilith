//! Lets the kernel keep an `Arc` of each plugin while the SDK registry owns a box.

use std::sync::Arc;

use axum::Router;
use lilith_sdk::{
    Block, CliCommand, EventHandler, JobHandler, McpTool, MigrationSrc, Panel, Plugin,
};

pub(crate) struct Shared(pub Arc<dyn Plugin>);

impl Plugin for Shared {
    fn manifest(&self) -> &'static str {
        self.0.manifest()
    }
    fn required_capabilities(&self) -> Vec<String> {
        self.0.required_capabilities()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        self.0.migrations()
    }
    fn routes(&self) -> Option<Router> {
        self.0.routes()
    }
    fn panels(&self) -> Vec<Panel> {
        self.0.panels()
    }
    fn blocks(&self) -> Vec<Block> {
        self.0.blocks()
    }
    fn jobs(&self) -> Vec<JobHandler> {
        self.0.jobs()
    }
    fn events(&self) -> Vec<EventHandler> {
        self.0.events()
    }
    fn mcp_tools(&self) -> Vec<McpTool> {
        self.0.mcp_tools()
    }
    fn cli(&self) -> Vec<CliCommand> {
        self.0.cli()
    }
}
