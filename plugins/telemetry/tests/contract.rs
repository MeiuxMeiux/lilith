//! The plugin contract every lilith plugin runs: manifest valid, migrations additive,
//! tables prefixed `telemetry_`, disabled = inert. Suite: lilith-sdk tests/contract.

use crate::common;
#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;

use std::sync::Arc;

use lilith_plugin_telemetry::TelemetryPlugin;

#[test]
fn passes_the_plugin_contract_and_disabled_route_is_404() {
    // `inert` asserts /schema is 404 before enable and after disable, 200 while enabled.
    let failures = contract::run(Arc::new(TelemetryPlugin::default()), &["/schema"]);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn wired_plugin_routes_are_inert_while_disabled() {
    let (t, _, _) = common::telemetry("contract_wired");
    let failures = contract::run(Arc::new(TelemetryPlugin::new(t)), &["/schema"]);
    assert!(failures.is_empty(), "{failures:#?}");
}
