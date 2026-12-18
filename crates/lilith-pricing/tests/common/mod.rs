//! Shared fixture loaders for the Nocturne price book.
#![allow(dead_code)]
use lilith_pricing::{quote, Policy, PriceBook, Quote, QuoteRequest};

pub fn fixture(name: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(p).expect("fixture")
}

pub fn book() -> PriceBook {
    PriceBook::from_json(&fixture("nocturne_book.json")).expect("book")
}

pub fn policy() -> Policy {
    Policy::from_json(&fixture("nocturne_policy.json")).expect("policy")
}

/// No cap, no floor, same coupons.
pub fn open_policy() -> Policy {
    Policy {
        cap_bps: None,
        labour_floor_bps: 0,
        ..policy()
    }
}

/// Build a request from (sku, qty, knobs) and coupon codes.
pub fn req(lines: &[(&str, u32, &[&str])], coupons: &[&str]) -> QuoteRequest {
    let lines = lines
        .iter()
        .map(|(sku, qty, knobs)| serde_json::json!({ "sku": sku, "qty": qty, "knobs": knobs }))
        .collect::<Vec<_>>();
    let v = serde_json::json!({ "lines": lines, "coupons": coupons });
    QuoteRequest::from_json(&v.to_string()).expect("request")
}

pub fn q(lines: &[(&str, u32, &[&str])], coupons: &[&str], p: &Policy) -> Quote {
    quote(&book(), &req(lines, coupons), p).expect("quote")
}

/// (source, cents) pairs for compact asserts.
pub fn adj(q: &Quote) -> Vec<(String, i64)> {
    q.adjustments
        .iter()
        .map(|a| (a.source.clone(), a.cents))
        .collect()
}

pub fn identity(q: &Quote) {
    let off: i64 = q.adjustments.iter().map(|a| a.cents).sum();
    assert_eq!(q.total_cents, q.subtotal_cents - off);
    assert!(q.total_cents >= 0);
}
