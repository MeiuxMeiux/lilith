//! Shared by `sms.rs` and `sms_admin.rs`: the test webhook key, members by role, row
//! counts and signed form webhooks against the rig's mount URL.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::Request;
use lilith_auth::rbac;
use lilith_plugin_sms::{sig, SIG_HEADER};
use lilithd::audit::ChainHook;

use crate::rig::{Rig, Who};

/// A fake webhook key for tests only (never a real secret).
pub const KEY: &[u8] = b"nocturne-test-webhook-key";
pub const BASE: &str = "http://127.0.0.1:8787/p/sms";
pub const TO: &str = "+15550100042";

pub fn member(r: &Rig, owner: &Who, name: &str, role: &str) -> Who {
    let st = &r.booted.state;
    let user = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, name, role)
    })
    .unwrap();
    r.who(user)
}

pub fn count(r: &Rig, q: &str) -> i64 {
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
}

/// A form webhook to `/p/sms<path>`, signed with `key` (None = unsigned).
pub fn hook(path: &str, from: &str, body: &str, key: Option<&[u8]>) -> Request<Body> {
    let p = vec![
        ("from".to_owned(), from.to_owned()),
        ("body".to_owned(), body.to_owned()),
    ];
    let form: String = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(&p)
        .finish();
    let mut b = Request::post(format!("/p/sms{path}"))
        .header("content-type", "application/x-www-form-urlencoded");
    if let Some(k) = key {
        b = b.header(SIG_HEADER, sig::sign(k, &format!("{BASE}{path}"), &p));
    }
    b.body(Body::from(form)).unwrap()
}

/// Every file under `dir`, recursively (the byte scan for plaintext numbers).
pub fn files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(files(&p));
        } else {
            out.push(p);
        }
    }
    out
}
