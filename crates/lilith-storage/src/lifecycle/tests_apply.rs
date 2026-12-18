//! apply on replayed, hand-written fixtures (no network, no real account).

use std::sync::atomic::Ordering;
use std::sync::Arc;

use lilith_egress::ZeroCap;

use super::tests_fx::{gcs, plan, r2, run, Count, HUMAN};
use super::{apply, diff, Applied, Lifecycle, LifecycleError};
use crate::naming::{BucketKind, ProvisionToken, TokenScope};
use crate::StorageError;

#[test]
fn without_yes_nothing_is_sent_even_for_an_agent() {
    let c = Arc::new(Count::default());
    let t = r2(BucketKind::Private, c.clone());
    for scope in [TokenScope::Human, TokenScope::Agent] {
        let out = run(apply(
            &plan(BucketKind::Private),
            false,
            ProvisionToken { scope },
            &t,
        ));
        assert_eq!(out.unwrap(), Applied::DryRun);
    }
    assert_eq!(c.0.load(Ordering::SeqCst), 0);
}

#[test]
fn yes_needs_human_scope_and_matching_bucket_and_changes() {
    let c = Arc::new(Count::default());
    let t = r2(BucketKind::Private, c.clone());
    let agent = ProvisionToken {
        scope: TokenScope::Agent,
    };
    let e = run(apply(&plan(BucketKind::Private), true, agent, &t)).unwrap_err();
    assert!(matches!(
        e,
        LifecycleError::NotHumanScope(TokenScope::Agent)
    ));
    let e = run(apply(&plan(BucketKind::Dl), true, HUMAN, &t)).unwrap_err();
    assert!(matches!(e, LifecycleError::BucketMismatch { .. }));
    let lc = Lifecycle::desired("nocturne-private", BucketKind::Private).unwrap();
    let same = diff(lc.rules(), &lc);
    assert_eq!(
        run(apply(&same, true, HUMAN, &t)).unwrap(),
        Applied::Unchanged
    );
    assert_eq!(c.0.load(Ordering::SeqCst), 0);
}

#[test]
fn yes_writes_once_through_egress_on_replay() {
    let c = Arc::new(Count::default());
    let t = r2(BucketKind::Private, c.clone());
    let out = run(apply(&plan(BucketKind::Private), true, HUMAN, &t)).unwrap();
    assert_eq!(out, Applied::Written { status: 200 });
    let g = gcs(BucketKind::Backups, c.clone());
    let out = run(apply(&plan(BucketKind::Backups), true, HUMAN, &g)).unwrap();
    assert_eq!(out, Applied::Written { status: 200 });
    assert_eq!(c.0.load(Ordering::SeqCst), 2);
}

#[test]
fn provider_refusal_is_a_typed_credential_error() {
    let g = gcs(BucketKind::Dl, Arc::new(Count::default()));
    let e = run(apply(&plan(BucketKind::Dl), true, HUMAN, &g)).unwrap_err();
    let LifecycleError::Storage(StorageError::Credentials { code, .. }) = e else {
        panic!("{e}")
    };
    assert_eq!(code, "AccessDenied");
}

#[test]
fn zero_cap_refuses_even_replay() {
    let t = r2(BucketKind::Media, Arc::new(ZeroCap));
    let e = run(apply(&plan(BucketKind::Media), true, HUMAN, &t)).unwrap_err();
    assert!(
        matches!(e, LifecycleError::Storage(StorageError::Refused(_))),
        "{e}"
    );
}

#[test]
fn request_is_signed_put_with_r2_checksum() {
    let t = r2(BucketKind::Private, Arc::new(Count::default()));
    let req = t.request("<x/>").unwrap();
    assert_eq!(
        req.url,
        "https://nocturne.r2.example/nocturne-private?lifecycle="
    );
    assert_eq!(req.capability, "storage.nocturne-private.a");
    let h = |n: &str| {
        req.headers
            .iter()
            .find(|(k, _)| k == n)
            .map(|(_, v)| v.clone())
    };
    let auth = h("authorization").unwrap();
    assert!(auth.contains("SignedHeaders=content-type;host;x-amz-checksum-sha256;"));
    // sha256("<x/>") in base64, checked against a known vector shape (44 chars, '=' pad).
    let sum = h("x-amz-checksum-sha256").unwrap();
    assert_eq!((sum.len(), sum.ends_with('=')), (44, true));
    assert_eq!(super::target::b64(b"foob"), "Zm9vYg==");
    assert_eq!(super::target::b64(b"fooba"), "Zm9vYmE=");
    assert_eq!(super::target::b64(b"foobar"), "Zm9vYmFy");
    let g = gcs(BucketKind::Dl, Arc::new(Count::default()));
    let req = g.request("<x/>").unwrap();
    assert!(req
        .headers
        .iter()
        .all(|(k, _)| k != "x-amz-checksum-sha256"));
}
