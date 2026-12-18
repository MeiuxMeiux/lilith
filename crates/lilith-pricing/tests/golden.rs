//! W5-01a: golden quote for the Nocturne fixture (book + policy + request).
//! Regenerate deliberately with LILITH_PRICING_BLESS=1 and review the diff.
use crate::common;
use common::{book, fixture, policy};
use lilith_pricing::{quote, QuoteRequest};

#[test]
fn nocturne_golden_quote() {
    let req = QuoteRequest::from_json(&fixture("nocturne_request.json")).expect("request");
    let q = quote(&book(), &req, &policy()).expect("quote");
    common::identity(&q);
    let got = serde_json::to_string_pretty(&q).expect("json") + "\n";
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nocturne_quote.json");
    if std::env::var_os("LILITH_PRICING_BLESS").is_some() {
        std::fs::write(&path, &got).expect("bless");
    }
    assert_eq!(got, fixture("nocturne_quote.json"));
}
