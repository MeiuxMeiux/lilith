//! W5-02a status writer: the transition table is exact and illegal moves are refused.
use lilith_pay::*;
use std::sync::Arc;

fn usd() -> Currency {
    Currency::parse("USD").expect("currency")
}
fn manual() -> ManualDriver {
    ManualDriver::new(Arc::new(MemLedger::new()), vec![usd()])
}

#[test]
fn illegal_transitions_are_refused() {
    let d = manual();
    let id = d.authorize(Money(100), usd(), "o").expect("auth");
    assert_eq!(
        d.refund(&id, Money(1), usd()).map_err(|e| e.code),
        Err(codes::ILLEGAL)
    );
    d.void(&id).expect("void pending");
    assert_eq!(
        d.capture(&id, Money(100), usd(), "op").map_err(|e| e.code),
        Err(codes::ILLEGAL)
    );
    assert_eq!(d.void(&id).map_err(|e| e.code), Err(codes::ILLEGAL));
    let id = d.authorize(Money(100), usd(), "o").expect("auth");
    d.capture(&id, Money(100), usd(), "op").expect("capture");
    assert_eq!(d.void(&id).map_err(|e| e.code), Err(codes::ILLEGAL));
    assert_eq!(
        d.capture(&id, Money(100), usd(), "op").map_err(|e| e.code),
        Err(codes::ILLEGAL)
    );
}

#[test]
fn transition_table_is_exact() {
    use Status::*;
    let all = [
        Pending,
        Authorized,
        Captured,
        PartiallyRefunded,
        Refunded,
        Voided,
    ];
    let legal = [
        (Pending, Authorized),
        (Authorized, Captured),
        (Captured, Refunded),
        (Captured, PartiallyRefunded),
        (PartiallyRefunded, PartiallyRefunded),
        (PartiallyRefunded, Refunded),
        (Pending, Voided),
        (Authorized, Voided),
    ];
    for a in all {
        for b in all {
            assert_eq!(
                a.can_go(b),
                legal.contains(&(a, b)),
                "{} -> {}",
                a.as_str(),
                b.as_str()
            );
        }
    }
}
