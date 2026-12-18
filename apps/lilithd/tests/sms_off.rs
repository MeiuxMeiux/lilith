//! W5-11b: the default build (and full builds) compile sms out: with every compiled
//! plugin enabled, `/p/sms/*` is a 404 and no `sms` plugin is registered.
#![cfg(not(feature = "sms"))]

use crate::rig;

#[tokio::test]
async fn default_build_has_no_sms_routes() {
    let r = rig::rig();
    r.enable_all();
    let ids = r.booted.state.plugins.ids().to_vec();
    assert!(!ids.iter().any(|i| i == "sms"), "{ids:?}");
    for (m, p) in [
        ("GET", "/p/sms/ping"),
        ("GET", "/p/sms/admin/state"),
        ("POST", "/p/sms/hook/inbound"),
    ] {
        assert_eq!(r.call(m, p, None, false, None).await.0, 404, "{m} {p}");
    }
}
