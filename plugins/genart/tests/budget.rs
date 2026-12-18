//! G9-02 in replay mode: price before run, $0 cap refused with a raise hint, repeats
//! served at $0 from the stored result, zero live calls (release: budget_release.rs).

use crate::common;

use std::sync::Arc;

use common::spend::{Book, St};
use common::{block_on, text, Fx, Granting, NOW};
use genart::budget::{self, art_scope, BudgetError, Plan};
use genart::providers::imagerouter::ImageRouter;
use genart::providers::models;
use genart::providers::openrouter::OpenRouter;
use genart::providers::ImageRequest;

const SCOPE: &str = "nocturne.art";

fn banner() -> ImageRequest {
    ImageRequest {
        model: "nocturne/ember-range".into(),
        prompt: "A violet Nocturne banner, calm waves".into(),
        size: "1024x1024".into(),
        n: 2,
        at_ms: NOW,
    }
}

#[test]
fn zero_cap_refuses_before_sending_and_says_how_to_raise() {
    assert_eq!(art_scope("nocturne"), SCOPE);
    let fx = Fx::new(Arc::new(Granting::default()));
    let ctx = fx.ctx();
    let ir = ImageRouter::default();
    block_on(models::list(&ctx, &ir.list_source(), NOW)).unwrap();
    let book = Book::zero();
    let plan = Plan {
        spend: &book,
        scope: SCOPE,
        pinned: ir.pinned,
    };
    let q = budget::quote_image(&ctx, &plan, "imagerouter", &banner()).unwrap();
    assert_eq!(
        (q.micro_usd, q.cached),
        (100_000, false),
        "estimate shown first"
    );
    let shown = q.refusal.expect("a $0 cap refuses in the quote");
    let err = block_on(budget::image(&ctx, &plan, &ir, &banner())).unwrap_err();
    let BudgetError::Capped(hit) = &err else {
        panic!("{err}")
    };
    assert_eq!((hit.cap_micros, hit.period), (0, "month"));
    let hint = err.to_string();
    assert_eq!(hint, shown);
    for w in [
        "capped at $0",
        "$0.10",
        "not sent",
        "Nothing was charged",
        "Admin > Budgets",
        "owner",
        "step-up",
        "only lower",
    ] {
        assert!(hint.contains(w), "hint lacks {w:?}: {hint}");
    }
    assert_eq!(
        fx.sent(),
        1,
        "only the free model list left; the paid call did not"
    );
    assert!(book.states().is_empty(), "nothing held");
    assert_eq!(fx.count("SELECT COUNT(*) FROM genart_results"), 0);
}

#[test]
fn identical_request_is_served_from_the_stored_result_at_zero() {
    let fx = Fx::new(Arc::new(Granting::default()));
    let ctx = fx.ctx();
    let or = OpenRouter::default();
    block_on(models::list(&ctx, &or.list_source(), NOW)).unwrap();
    let book = Book::month(SCOPE, 1_000_000);
    let plan = Plan {
        spend: &book,
        scope: SCOPE,
        pinned: or.pinned,
    };
    let req = text("nocturne/quill-1");
    let first = block_on(budget::text(&ctx, &plan, &or, &req)).unwrap();
    assert_eq!((first.cost_micro_usd, first.cached), (145, false));
    assert_eq!(book.states(), vec![St::Committed(145)]);
    let sent = fx.sent();
    // Same request later the same day or not: the clock is not part of the key.
    let later = genart::providers::TextRequest {
        at_ms: NOW + 7_200_000,
        ..req.clone()
    };
    let again = block_on(budget::text(&ctx, &plan, &or, &later)).unwrap();
    assert_eq!((again.cost_micro_usd, again.cached), (0, true));
    assert_eq!(again.out.text, first.out.text);
    assert_eq!(again.out.estimate.micro_usd, 0);
    assert_eq!(fx.sent(), sent, "a repeat makes zero calls");
    assert_eq!(book.states().len(), 1, "a repeat holds nothing");
    let q = budget::quote_text(&ctx, &plan, "openrouter", &req).unwrap();
    assert_eq!((q.micro_usd, q.cached, q.refusal), (0, true, None));
    assert_eq!(
        fx.count("SELECT COUNT(*) FROM genart_calls WHERE outcome = 'dedupe'"),
        1
    );
    // A different prompt is a different request: quoted at full price.
    let other = genart::providers::TextRequest {
        prompt: "Another line.".into(),
        ..req
    };
    let q = budget::quote_text(&ctx, &plan, "openrouter", &other).unwrap();
    assert!(!q.cached && q.micro_usd > 0);
    // The stored row keeps no prompt text.
    let n = fx.count("SELECT COUNT(*) FROM genart_results WHERE output LIKE '%harbor at dusk%'");
    assert_eq!(n, 0);
}
