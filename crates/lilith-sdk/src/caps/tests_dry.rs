//! Dry-run mode (SEC-M M6): egress and bucket calls are recorded and refused, the host
//! ports are never reached; grant checks still run first and still audit denials.

use std::sync::atomic::{AtomicUsize, Ordering};

use lilith_vault::SecretHandle;

use crate::caps::tests::{Audit, Fx, MANIFEST, URL};
use crate::caps::*;
use crate::Manifest;

/// Ports that only count how often they were reached.
#[derive(Default)]
struct Counting(AtomicUsize);
impl EgressPort for Counting {
    fn send(&self, _req: HttpRequest) -> HttpFuture<'_> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Err("sent".to_string()) })
    }
}
impl BucketPort for Counting {
    fn put(&self, _b: &str, _k: &str, _bytes: &[u8]) -> Result<(), String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn get(&self, _b: &str, _k: &str) -> Result<Vec<u8>, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    }
    fn head(&self, _b: &str, _k: &str) -> Result<Option<u64>, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(None)
    }
}

fn ctx<'a>(fx: &'a Fx, audit: &'a Audit, c: &'a Counting) -> Ctx<'a, SecretHandle> {
    let (m, _) = Manifest::parse(MANIFEST).unwrap();
    #[rustfmt::skip]
    let ports = Ports { audit, secrets: &fx.vault, egress: c, buckets: c };
    Ctx::new(Grants::from_manifest(&m).unwrap(), &fx.store, ports)
}

#[tokio::test]
async fn dry_run_records_intents_and_never_reaches_a_port() {
    let fx = Fx::new();
    let (audit, c, intents) = (Audit(fx.store.clone()), Counting::default(), Intents::new());
    let live = ctx(&fx, &audit, &c);
    assert!(!live.is_dry());
    let dry = ctx(&fx, &audit, &c).dry(&intents);
    assert!(dry.is_dry());
    let mut req = HttpRequest::get("notes:fetch", &format!("{URL}?key=hush#frag"));
    req.headers.push(("authorization".into(), "hush".into()));
    let e = dry.http(req).await.unwrap_err();
    assert!(matches!(e, CapError::DryRun(Intent::Http { .. })), "{e}");
    let b = dry.bucket("notes").unwrap();
    assert!(matches!(
        b.put("a/b.txt", b"12345"),
        Err(CapError::DryRun(_))
    ));
    assert!(matches!(b.get("a/b.txt"), Err(CapError::DryRun(_))));
    assert!(matches!(b.head("a/b.txt"), Err(CapError::DryRun(_))));
    assert_eq!(c.0.load(Ordering::SeqCst), 0, "no port reached");
    let got = intents.take();
    assert_eq!(got[0], Intent::http("notes:fetch", "GET", URL));
    assert!(
        !format!("{got:?}").contains("hush"),
        "no query, header or body kept"
    );
    #[rustfmt::skip]
    assert_eq!(got[1], Intent::Put { bucket: "notes".into(), key: "a/b.txt".into(), bytes: 5 });
    assert_eq!(got.len(), 4);
    assert!(intents.take().is_empty(), "drained");
    // The live context does reach the port.
    let _ = live.bucket("notes").unwrap().head("a");
    assert_eq!(c.0.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn dry_run_still_checks_grants_and_survives_bound() {
    let fx = Fx::new();
    let (audit, c, intents) = (Audit(fx.store.clone()), Counting::default(), Intents::new());
    let dry = ctx(&fx, &audit, &c).dry(&intents);
    let e = dry.http(HttpRequest::get(
        "notes:fetch",
        "https://elsewhere.example/x",
    ));
    assert!(
        e.await.unwrap_err().denied().is_some(),
        "denial, not an intent"
    );
    assert!(dry.bucket("mail").unwrap_err().denied().is_some());
    assert_eq!(fx.audit_rows().len(), 2, "denials still audited");
    let d = Deferred::new();
    fx.store
        .write(|conn| {
            let b = dry.bound(conn, &d);
            assert!(b.is_dry() && b.is_bound());
            assert!(matches!(
                b.bucket("notes").unwrap().put("k", b"x"),
                Err(CapError::DryRun(_))
            ));
            Ok(())
        })
        .unwrap();
    assert_eq!(c.0.load(Ordering::SeqCst), 0);
    assert_eq!(intents.take().len(), 1);
}
