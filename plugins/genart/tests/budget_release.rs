//! G9-02 in replay mode: a failed call releases its hold (nothing stored, the room is
//! free again); a request over a non-zero cap is refused with numbers, unsent.

use crate::common;

use std::sync::Arc;

use common::spend::{Book, St};
use common::{block_on, text, Fx, Granting, PIN};
use genart::budget::{self, BudgetError, Plan};
use genart::providers::compat::Compat;
use genart::providers::TextProvider;

const SCOPE: &str = "nocturne.art";

#[test]
fn failure_releases_the_hold_and_a_small_cap_refuses_with_numbers() {
    let fx = Fx::new(Arc::new(Granting::default()));
    let ctx = fx.ctx();
    let book = Book::month(SCOPE, 1_000);
    let plan = Plan {
        spend: &book,
        scope: SCOPE,
        pinned: PIN,
    };
    // No recorded fixture for /v9: replay fails, the hold is released, nothing stored.
    let off = Compat::new("https://llm.nocturne.example/v9", PIN).unwrap();
    let req = text("nocturne/quill-1");
    let err = block_on(budget::text(&ctx, &plan, &off, &req)).unwrap_err();
    assert!(matches!(err, BudgetError::Gen(_)), "{err}");
    assert_eq!(book.states(), vec![St::Released]);
    assert_eq!(fx.count("SELECT COUNT(*) FROM genart_results"), 0);
    // The released hold frees the room: the same request runs and commits once.
    let on = Compat::new("https://llm.nocturne.example/v1", PIN).unwrap();
    let ok = block_on(budget::text(&ctx, &plan, &on, &req)).unwrap();
    assert_eq!(ok.out.text, "Nocturne opens at dusk.");
    assert_eq!(book.states(), vec![St::Released, St::Committed(145)]);
    assert_eq!(
        TextProvider::<lilith_vault::SecretHandle>::id(&on),
        "compat:llm.nocturne.example"
    );
    // Over a non-zero cap: refused with spent and cap in the hint, nothing sent.
    let sent = fx.sent();
    let big = genart::providers::TextRequest {
        max_tokens: 4_000,
        ..req
    };
    let err = block_on(budget::text(&ctx, &plan, &on, &big)).unwrap_err();
    let hint = err.to_string();
    assert!(
        hint.contains("would pass the nocturne.art month cap of $0.01"),
        "{hint}"
    );
    assert!(hint.contains("Admin > Budgets"), "{hint}");
    assert_eq!(fx.sent(), sent);
    assert_eq!(book.states().len(), 2);
}
