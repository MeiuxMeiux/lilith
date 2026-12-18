//! Opaque `Debug` for the service and the plugin (no store or host internals printed).

use crate::{Runs, RunsPlugin};

impl std::fmt::Debug for Runs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Runs")
    }
}

impl std::fmt::Debug for RunsPlugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RunsPlugin")
    }
}
