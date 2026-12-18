//! The plugin contract: manifest valid, migrations additive, objects prefixed `sms_`,
//! disabled = inert. Suite: lilith-sdk tests/contract.

#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;

use std::sync::Arc;

use lilith_sdk::Plugin;

#[test]
fn passes_the_plugin_contract() {
    let failures = contract::run(Arc::new(lilith_plugin_sms::SmsPlugin), &[]);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// SEC1-P12b: `hook_secret` holds a vault secret NAME (`sms/...`), never the value, so the
/// schema flags it `x-lilith-plain` and the host's unflagged-secret check lets saves through.
#[test]
fn hook_secret_is_a_plain_vault_ref() {
    let s = lilith_plugin_sms::SmsPlugin.settings_schema().unwrap();
    let v: serde_json::Value = serde_json::from_str(s).unwrap();
    assert_eq!(v["properties"]["hook_secret"]["x-lilith-plain"], true);
}
