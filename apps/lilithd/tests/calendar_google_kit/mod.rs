//! DS-43 test kit: a booted product whose host replays `calendar:google` from fixtures,
//! with fake Nocturne tokens in the vault.
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::sync::Arc;

use lilith_egress::{Egress, ZeroCap};
use lilith_kernel::plugins::ports::{Buckets, EgressHttp, Host, StoreAudit, VaultSecrets};
use lilith_plugin_calendar::google::{
    Call, Val, ACCESS_NAME, CLIENT_SECRET_NAME, REFRESH_NAME, TOKEN_URL,
};
use lilith_vault::{MasterKey, Vault};
use lilithd::wire::calendar::{google_cap, ID};
use lilithd::wire::{egress_registry, Wiring};

use super::rig;

/// Fake, runtime-only values (fictional product "Nocturne").
pub const REFRESH: &str = "nocturne-fake-refresh/7d";
pub const CLIENT: &str = "nocturne-fake-client-secret";
pub const ACCESS: &str = "nocturne-fake-access-1";

#[allow(missing_debug_implementations)]
pub struct Kit {
    pub r: rig::Rig,
    pub wiring: Wiring,
}

/// A booted product with a host whose egress replays `calendar:google` from fixtures.
pub fn kit() -> Kit {
    let r = rig::rig();
    let data = r.dir.path().join("data");
    let store = r.booted.state.store.clone();
    let vault = Vault::open(store.clone(), MasterKey::load_or_create(&data).unwrap().0).unwrap();
    for (n, v) in [
        (REFRESH_NAME, REFRESH),
        (CLIENT_SECRET_NAME, CLIENT),
        (ACCESS_NAME, ACCESS),
    ] {
        vault.put(n, v.as_bytes()).unwrap();
    }
    let reg = egress_registry().with(google_cap());
    let fx = r.dir.path().join("fixtures");
    std::fs::create_dir_all(&fx).unwrap();
    let host = Host {
        audit: StoreAudit(store),
        secrets: VaultSecrets(vault),
        egress: EgressHttp(Egress::replay(reg, Arc::new(ZeroCap), fx)),
        buckets: Buckets::default(),
    };
    let wiring = Wiring::default();
    assert!(wiring.attach(&r.booted.state.plugins, host));
    Kit { r, wiring }
}

pub fn refresh_call(secret: &'static str) -> Call {
    Call {
        method: "POST",
        url: TOKEN_URL.into(),
        bearer: None,
        form: vec![
            ("grant_type", Val::Plain("refresh_token".into())),
            ("refresh_token", Val::Secret(secret)),
            ("client_id", Val::Plain("nocturne.apps".into())),
            ("client_secret", Val::Secret(CLIENT_SECRET_NAME)),
        ],
        json: None,
    }
}

pub fn denials(k: &Kit) -> i64 {
    let q = "SELECT count(*) FROM audit_log WHERE action = 'plugin.cap.denied'";
    k.r.booted
        .state
        .store
        .read(|c| c.one::<(i64,)>(q, []))
        .unwrap()
        .0
}

/// The calendar manifest's granted secret names.
pub fn grant(k: &Kit) -> BTreeSet<String> {
    let (plugins, _) = k.wiring.get().unwrap();
    plugins
        .manifest(ID)
        .unwrap()
        .secrets
        .iter()
        .cloned()
        .collect()
}
