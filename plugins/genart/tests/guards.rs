//! G9-01 refusals: unknown price, unlisted compat host and the $0 cap all stop before
//! anything is sent; keys stay `Bearer lilith-secret-ref:<name>` everywhere but the vault.

use crate::common;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use common::{block_on, fixtures, text, Fx, Granting, KEY, NOW, PIN};
use genart::providers::compat::Compat;
use genart::providers::openrouter::{OpenRouter, SECRET};
use genart::providers::{models, GenError, TextProvider, BEARER_REF, SECRET_REF};

#[test]
fn unknown_model_price_is_refused_with_zero_egress() {
    let ledger = Arc::new(Granting::default());
    let fx = Fx::new(ledger.clone());
    let ctx = fx.ctx();
    let or = OpenRouter::default();
    // No snapshot and no pin: refused.
    let e = block_on(or.text(&ctx, &text("nocturne/quill-1"))).unwrap_err();
    assert!(matches!(e, GenError::UnknownPrice { .. }), "{e}");
    block_on(models::list(&ctx, &or.list_source(), NOW)).unwrap();
    let before = fx.sent();
    for model in ["nocturne/unknown", "nocturne/variable"] {
        let e = block_on(or.text(&ctx, &text(model))).unwrap_err();
        assert!(matches!(e, GenError::UnknownPrice { .. }), "{model}: {e}");
    }
    let c = Compat::new("https://llm.nocturne.example/v1", PIN).unwrap();
    let e = block_on(TextProvider::text(&c, &ctx, &text("nocturne/unpinned"))).unwrap_err();
    assert!(matches!(e, GenError::UnknownPrice { .. }), "{e}");
    assert_eq!(fx.sent(), before, "zero egress calls for unknown prices");
    assert_eq!(ledger.reserved.load(Ordering::SeqCst), 0);
    let refused = "SELECT COUNT(*) FROM genart_calls WHERE outcome = 'refused:unknown_price'";
    assert_eq!(fx.count(refused), 4);
}

#[test]
fn zero_cap_refuses_paid_calls_even_in_replay() {
    let fx = Fx::zero_cap();
    let ctx = fx.ctx();
    let or = OpenRouter::default();
    block_on(models::list(&ctx, &or.list_source(), NOW)).unwrap(); // free capability
    let e = block_on(or.text(&ctx, &text("nocturne/quill-1"))).unwrap_err();
    assert!(e.to_string().contains("$0 default cap"), "{e}");
    let failed = "SELECT COUNT(*) FROM genart_calls WHERE outcome = 'failed'";
    assert_eq!(fx.count(failed), 1);
}

#[test]
fn compat_host_must_be_on_the_egress_allowlist() {
    let fx = Fx::with(Arc::new(Granting::default()), false);
    let ctx = fx.ctx();
    let c = Compat::new("https://llm.nocturne.example/v1", PIN).unwrap();
    let e = block_on(TextProvider::text(&c, &ctx, &text("nocturne/quill-1"))).unwrap_err();
    let GenError::Cap(cap) = &e else {
        panic!("{e}")
    };
    assert!(cap.denied().is_some(), "{e}");
    assert_eq!(fx.sent(), 0);
    let audit = fx.audit.0.lock().unwrap();
    assert!(audit.iter().any(|r| r.contains("plugin.cap.denied")));
    assert!(Compat::new("http://llm.nocturne.example/v1", PIN).is_err());
}

#[test]
fn secret_header_stays_a_ref_in_requests_logs_and_fixtures() {
    let fx = Fx::new(Arc::new(Granting::default()));
    let ctx = fx.ctx();
    let or = OpenRouter::default();
    block_on(models::list(&ctx, &or.list_source(), NOW)).unwrap();
    block_on(or.text(&ctx, &text("nocturne/quill-1"))).unwrap();
    let marker = format!("{BEARER_REF}{SECRET}");
    for s in fx.wire.seen.lock().unwrap().iter() {
        assert_eq!(s.secret_refs, vec![marker.clone()], "{}", s.url);
        assert!(!s
            .headers
            .iter()
            .any(|(_, v)| v.contains(KEY) || v.contains(SECRET_REF)));
        assert!(!String::from_utf8_lossy(&s.body).contains("nocturne-fake"));
    }
    // Token scan: no key, bearer token or key-shaped string in any fixture.
    for f in std::fs::read_dir(fixtures()).unwrap() {
        let body = std::fs::read_to_string(f.unwrap().path()).unwrap();
        for bad in ["nocturne-fake", "Bearer ", "sk-", "authorization"] {
            assert!(
                !body
                    .to_ascii_lowercase()
                    .contains(&bad.to_ascii_lowercase()),
                "{bad}"
            );
        }
    }
    // Logs hold hashes + sizes only: no prompt text, no key.
    let rows: Vec<(String,)> = fx
        .store
        .read(|c| {
            c.all(
                "SELECT group_concat(prompt_sha256 || model || outcome) FROM genart_calls",
                [],
            )
        })
        .unwrap();
    assert!(!rows[0].0.contains("harbor") && !rows[0].0.contains(KEY));
    assert!(!fx.audit.0.lock().unwrap().iter().any(|r| r.contains(KEY)));
}
