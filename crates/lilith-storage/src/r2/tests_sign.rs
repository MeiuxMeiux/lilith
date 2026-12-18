//! SigV4 header and presign against reference values from an independent HMAC
//! implementation; no secret in Debug output or fixtures.

use std::path::PathBuf;

use super::tests::{fx, k};
use crate::{ObjectStore, SigningKey};

#[test]
fn sigv4_header_matches_reference_and_signs_cache_control() {
    let f = fx();
    let o = super::PutOptions::default();
    let headers = f.store.put_headers(&o).unwrap();
    let key = k("img/hello.txt");
    let c = super::Call {
        class: crate::OpClass::A,
        method: lilith_egress::Method::PUT,
        key: &key,
        query: Vec::new(),
        headers,
        body: Some(b"hello nocturne".to_vec()),
    };
    let req = f.store.signed(c).unwrap();
    let get = |n: &str| {
        req.headers
            .iter()
            .find(|(k, _)| k == n)
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    assert_eq!(get("cache-control"), "public, max-age=31536000, immutable");
    assert_eq!(get("x-amz-date"), "20261119T030405Z");
    let want = "AWS4-HMAC-SHA256 Credential=NOCTURNETESTKEYID/20261119/auto/s3/aws4_request, \
        SignedHeaders=cache-control;host;x-amz-content-sha256;x-amz-date, \
        Signature=68f02505666823d068e5e8137419104ffdd20dd3d28f9e593e40a583fbb3364b";
    assert_eq!(get("authorization"), want);
    assert_eq!(req.capability, "storage.nocturne-media.a");
}

#[test]
fn presign_matches_reference() {
    let f = fx();
    let dummy = SigningKey::new(vec![7; 32]).unwrap();
    let url = f
        .store
        .sign_url(&k("img/hello.txt"), 1_795_057_445, 600, &dummy)
        .unwrap();
    assert!(url
        .starts_with("https://nocturne.r2.example/nocturne-media/img/hello.txt?X-Amz-Algorithm="));
    assert!(url.ends_with(
        "&X-Amz-Signature=cfac67ac261bc4f83d3d163667932dc23e888f7871887827b0048c2e7391824c"
    ));
    assert!(f
        .store
        .sign_url(&k("img/hello.txt"), 0, 604_801, &dummy)
        .is_err());
    assert_eq!(f.store.ops().signs, 1);
}

#[test]
fn no_secret_in_debug_or_fixtures() {
    let f = fx();
    let dbg = format!("{:?}", f.store);
    assert!(
        !dbg.contains("nocturne-test-secret") && dbg.contains("<redacted>"),
        "{dbg}"
    );
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/r2");
    for e in std::fs::read_dir(dir).unwrap() {
        let body = std::fs::read_to_string(e.unwrap().path()).unwrap();
        for bad in [
            "nocturne-test-secret",
            "Signature=",
            "AWS4-HMAC",
            "authorization",
        ] {
            assert!(!body.contains(bad), "fixture holds {bad}");
        }
    }
}
