//! G9-01 happy paths, all in replay mode: OpenRouter text, ImageRouter image, compat
//! text; the daily model-list cache; replay settles every paid reservation unsent.

use crate::common;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use common::{block_on, text, Fx, Granting, DAY, NOW, PIN};
use genart::providers::compat::Compat;
use genart::providers::imagerouter::ImageRouter;
use genart::providers::models;
use genart::providers::openrouter::OpenRouter;
use genart::providers::{Image, ImageProvider, ImageRequest, TextProvider};

#[test]
fn model_list_is_fetched_at_most_once_per_utc_day() {
    let fx = Fx::new(Arc::new(Granting::default()));
    let ctx = fx.ctx();
    let src = OpenRouter::default().list_source();
    let first = block_on(models::list(&ctx, &src, NOW)).unwrap();
    assert_eq!(fx.sent(), 1);
    let again = block_on(models::list(&ctx, &src, NOW + 3_600_000)).unwrap();
    assert_eq!(
        fx.sent(),
        1,
        "second fetch the same UTC day must make zero calls"
    );
    assert_eq!(first, again);
    // Only priced models are kept: the variable-price (-1) one is left out.
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].1.in_per_token, 1_000);
    block_on(models::list(&ctx, &src, NOW + DAY)).unwrap();
    assert_eq!(fx.sent(), 2, "a new UTC day fetches once more");
    let n = fx.count("SELECT COUNT(*) FROM genart_model_snapshots");
    assert_eq!(n, 2, "snapshots are appended, never replaced");
}

#[test]
fn text_image_and_compat_run_from_replay_fixtures_only() {
    let ledger = Arc::new(Granting::default());
    let fx = Fx::new(ledger.clone());
    let ctx = fx.ctx();
    let (or, ir) = (OpenRouter::default(), ImageRouter::default());
    block_on(models::list(&ctx, &or.list_source(), NOW)).unwrap();
    block_on(models::list(&ctx, &ir.list_source(), NOW)).unwrap();

    let t = block_on(or.text(&ctx, &text("nocturne/quill-1"))).unwrap();
    assert!(t.text.contains("Nocturne"));
    // 50 bytes -> 17 tokens * 1000 + 64 * 2000 nano = 145 micro-USD.
    assert_eq!(t.estimate.micro_usd, 145);

    let req = ImageRequest {
        model: "nocturne/ember-range".into(),
        prompt: "A violet Nocturne banner, calm waves".into(),
        size: "1024x1024".into(),
        n: 2,
        at_ms: NOW,
    };
    let img = block_on(ir.image(&ctx, &req)).unwrap();
    assert_eq!(
        img.images,
        vec![Image::B64("iVBORw0KGgoAAAANSUhEUg==".into())]
    );
    assert_eq!(img.estimate.micro_usd, 100_000, "range max (0.05) x 2");

    let c = Compat::new("https://llm.nocturne.example/v1", PIN).unwrap();
    let ct = block_on(TextProvider::text(&c, &ctx, &text("nocturne/quill-1"))).unwrap();
    assert_eq!(ct.text, "Nocturne opens at dusk.");

    // Zero live egress: every paid reservation was settled with sent = false (replay).
    assert_eq!(fx.sent(), 5);
    assert_eq!(ledger.reserved.load(Ordering::SeqCst), 3);
    assert_eq!(ledger.settled_unsent.load(Ordering::SeqCst), 3);
    // A request with no recorded fixture fails in replay instead of going live.
    let off = Compat::new("https://llm.nocturne.example/v9", PIN).unwrap();
    let err = block_on(TextProvider::text(&off, &ctx, &text("nocturne/quill-1"))).unwrap_err();
    assert!(err.to_string().contains("fixture"), "{err}");
    assert_eq!(ledger.settled_unsent.load(Ordering::SeqCst), 4);
    let ok = fx.count("SELECT COUNT(*) FROM genart_calls WHERE outcome = 'ok'");
    assert_eq!(ok, 3);
}
