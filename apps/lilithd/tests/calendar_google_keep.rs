//! DS-43: `calendar:google` is registered for the google token and API hosts only, and
//! the Keep port writes a token into the vault under a granted name only (write only:
//! the value comes back solely through a granted egress swap). No network.
#![cfg(feature = "calendar")]

use crate::rig;

use lilith_plugin_calendar::google::{Keep, ACCESS_NAME, CAP_GOOGLE};
use lilith_vault::{MasterKey, Vault};
use lilithd::wire::calendar::{google_cap, VaultKeep};
use lilithd::wire::egress_registry;

#[test]
fn google_capability_allows_only_google_api_hosts() {
    let reg = egress_registry().with(google_cap());
    let cap = reg.get(CAP_GOOGLE).expect("calendar:google registered");
    assert!(cap.allows("oauth2.googleapis.com", 443, false));
    assert!(cap.allows("www.googleapis.com", 443, false));
    for host in ["accounts.google.com", "nocturne.example", "127.0.0.1"] {
        assert!(!cap.allows(host, 443, false), "{host}");
    }
    assert!(!cap.allows("www.googleapis.com.evil.example", 443, false));
}

#[test]
fn keep_writes_granted_names_only() {
    let r = rig::rig();
    let keep = VaultKeep(r.booted.wiring.clone());
    keep.put(ACCESS_NAME, "nocturne-fake-access-2").unwrap();
    let err = keep
        .put("nocturne_mail_token", "nocturne-fake-x")
        .unwrap_err();
    assert!(err.contains("not granted"), "{err}");

    let data = r.dir.path().join("data");
    let store = r.booted.state.store.clone();
    let vault = Vault::open(store, MasterKey::load_or_create(&data).unwrap().0).unwrap();
    let meta = vault.meta(ACCESS_NAME).unwrap().expect("token stored");
    assert!(meta.last4.ends_with("s-2"), "{}", meta.last4);
    assert!(vault.meta("nocturne_mail_token").unwrap().is_none());
}
