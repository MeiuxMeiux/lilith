//! SigV4 (HMAC interop) header and query-signed URL on GCS against reference values
//! from an independent HMAC implementation; no secret in Debug output or fixtures.

use std::sync::Arc;

use lilith_egress::{Egress, Method, Registry, ZeroCap};

use super::tests::{fixtures, fx, k};
use super::{GcsConfig, GcsStore};
use crate::r2::Call;
use crate::{ObjectStore, OpClass, SigningKey, StorageError};

#[test]
fn sigv4_header_matches_reference_on_gcs_host() {
    let f = fx();
    let key = k("img/hello.txt");
    let cc = "public, max-age=31536000, immutable";
    let c = Call {
        class: OpClass::A,
        method: Method::PUT,
        key: &key,
        query: Vec::new(),
        headers: vec![("cache-control".into(), cc.into())],
        body: Some(b"hello nocturne".to_vec()),
    };
    let req = f.store.engine().signed(c).unwrap();
    let get = |n: &str| {
        let h = req.headers.iter().find(|(k, _)| k == n);
        h.map(|(_, v)| v.clone()).unwrap()
    };
    assert_eq!(get("x-amz-date"), "20261119T030405Z");
    let want = "AWS4-HMAC-SHA256 \
        Credential=GOOG1ENOCTURNETESTACCESSID/20261119/auto/s3/aws4_request, \
        SignedHeaders=cache-control;host;x-amz-content-sha256;x-amz-date, \
        Signature=91246b8e1ba677e499e990d6bcef6d1f9bcd5a3308bd0ba7db87898454ca3d46";
    assert_eq!(get("authorization"), want);
    assert_eq!(
        req.url,
        "https://storage.googleapis.com/nocturne-media/img/hello.txt"
    );
    assert_eq!(req.capability, "storage.nocturne-media.a");
}

#[test]
fn signed_get_url_matches_reference_and_is_capped() {
    let f = fx();
    let dummy = SigningKey::new(vec![7; 32]).unwrap();
    let url = f
        .store
        .sign_url(&k("img/hello.txt"), 1_795_057_445, 600, &dummy)
        .unwrap();
    let want = "https://storage.googleapis.com/nocturne-media/img/hello.txt?\
        X-Amz-Algorithm=AWS4-HMAC-SHA256&\
        X-Amz-Credential=GOOG1ENOCTURNETESTACCESSID%2F20261119%2Fauto%2Fs3%2Faws4_request&\
        X-Amz-Date=20261119T030405Z&X-Amz-Expires=600&X-Amz-SignedHeaders=host&\
        X-Amz-Signature=0be2eb50ba6850a3c9286c2120228c3b0ab36f4e624db5d38d74e896125713e6";
    assert_eq!(url, want);
    for ttl in [0, 604_801] {
        let r = f.store.presign_get(&k("img/hello.txt"), 0, ttl);
        assert!(matches!(r, Err(StorageError::BadConfig(_))), "{ttl}");
    }
    assert_eq!(f.store.ops().signs, 1);
}

#[test]
fn no_secret_in_debug_errors_or_fixtures() {
    let f = fx();
    let dbg = format!("{:?}", f.store);
    let leak = |s: &str| s.contains("nocturne-gcs-hmac-secret");
    assert!(!leak(&dbg) && dbg.contains("<redacted>"), "{dbg}");
    let err = f.store.get(&k("img/denied.txt")).unwrap_err();
    assert!(!leak(&format!("{err} {err:?}")));
    for e in std::fs::read_dir(fixtures()).unwrap() {
        let body = std::fs::read_to_string(e.unwrap().path()).unwrap();
        for bad in [
            "nocturne-gcs-hmac",
            "Signature=",
            "AWS4-HMAC",
            "authorization",
        ] {
            assert!(!body.contains(bad), "fixture holds {bad}");
        }
    }
}

#[test]
fn config_targets_gcs_only() {
    let f = fx();
    let e = f.store.engine().config();
    assert_eq!(
        (e.host.as_str(), e.region.as_str()),
        (super::GCS_HOST, "auto")
    );
    let cfg = GcsConfig::new("Bad_Bucket");
    let egress = Arc::new(Egress::replay(
        Registry::new(),
        Arc::new(ZeroCap),
        fixtures(),
    ));
    let r = GcsStore::new(cfg, egress, Arc::new(Dummy));
    assert!(matches!(r, Err(StorageError::BadConfig(_))));
}

#[derive(Debug)]
struct Dummy;

impl crate::r2::Sigv4Source for Dummy {
    fn access_key_id(&self) -> &str {
        "GOOG1EDUMMY"
    }
    fn signing_key(&self, _: &str, _: &str, _: &str) -> crate::Result<crate::SigningKey> {
        Err(StorageError::BadConfig("dummy"))
    }
}
