//! SEC-ML M11: one registry per plugin-state generation; a forked registry still
//! verifies the token live on every line.

mod common;

use common::host::host_rig;
use common::{notes, rig};
use lilith_kernel::mcp::RegistryCache;
use lilith_mcp::{Registry, Scope};
use serde_json::{json, Value};

#[test]
fn registry_is_built_once_per_plugin_generation() {
    let h = host_rig();
    let cache = RegistryCache::new();
    let build = || Ok(h.registry());
    let a = cache.get(&h.rig.store, build).unwrap();
    let b = cache.get(&h.rig.store, build).unwrap();
    assert_eq!((cache.builds(), a.len(), b.len()), (1, a.len(), a.len()));
    h.plugins.disable(notes::ID).unwrap();
    let kernel_only = || Ok(Registry::kernel().unwrap());
    let c = cache.get(&h.rig.store, kernel_only).unwrap();
    assert_eq!(
        (cache.builds(), c.len()),
        (2, Registry::kernel().unwrap().len())
    );
    let _ = cache.get(&h.rig.store, kernel_only).unwrap();
    assert_eq!(cache.builds(), 2);
    h.plugins.enable(notes::ID).unwrap();
    assert_eq!(cache.get(&h.rig.store, build).unwrap().len(), a.len());
    assert_eq!(cache.builds(), 3);
}

#[test]
fn forked_registry_still_verifies_live_per_line() {
    let r = rig();
    let m = r.mint(&[Scope::ContentEdit, Scope::UsersView]);
    let s = r.server_with(notes::full().fork(), &m.token);
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                      "params": {"name": "users.list"}})
    .to_string();
    assert_eq!(s.authenticated_for(&line), Ok(true));
    let ok: Value = serde_json::from_str(&s.handle(&line).unwrap()).unwrap();
    assert_eq!(ok["result"]["isError"], false, "{ok}");
    r.revoke(m.id);
    let gone: Value = serde_json::from_str(&s.handle(&line).unwrap()).unwrap();
    assert_eq!(gone["error"]["code"], -32001, "{gone}");
}
