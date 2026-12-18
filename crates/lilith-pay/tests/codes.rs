//! W5-02a: every error code is listed, unique and stable; currencies validate;
//! no floating point anywhere in src/ (recursive).
use lilith_pay::{codes, Currency, Money};
use std::collections::BTreeSet;

#[test]
fn codes_are_listed_unique_and_stable() {
    let want = [
        "pay.unconfigured",
        "pay.disabled",
        "pay.unsupported",
        "pay.no_route",
        "pay.illegal",
        "pay.currency_mismatch",
        "pay.over_capture",
        "pay.over_refund",
        "pay.invalid_amount",
        "pay.invalid_currency",
        "pay.not_found",
        "pay.ledger",
    ];
    assert_eq!(
        codes::ALL,
        want.as_slice(),
        "codes are append-only; update this list on add"
    );
    let set: BTreeSet<_> = codes::ALL.iter().collect();
    assert_eq!(set.len(), codes::ALL.len());
}

#[test]
fn currency_validation() {
    for ok in ["USD", "EUR", "JPY"] {
        assert_eq!(Currency::parse(ok).expect(ok).code(), ok);
    }
    for bad in ["", "us", "usd", "USDX", "U$D", "ÜSD", " USD"] {
        let e = Currency::parse(bad).expect_err(bad);
        assert_eq!(e.code, codes::INVALID_CURRENCY);
    }
    assert_eq!(
        Money(i64::MAX).checked_add(Money(1)).map_err(|e| e.code),
        Err(codes::INVALID_AMOUNT)
    );
}

#[test]
fn no_floats_in_src() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    let mut stack = vec![dir];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("src dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("read");
            seen += 1;
            for needle in ["f32", "f64"] {
                assert!(
                    !text.contains(needle),
                    "{} contains {needle}",
                    path.display()
                );
            }
        }
    }
    assert!(seen >= 5, "expected the crate sources, saw {seen}");
}
