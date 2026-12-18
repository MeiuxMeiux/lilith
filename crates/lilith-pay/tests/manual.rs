//! W5-02a manual driver + status writer: lifecycle, illegal transitions refused,
//! refunds never exceed captured (partial sums), currency mismatch refused.
use lilith_pay::*;
use std::sync::Arc;

fn cur(c: &str) -> Currency {
    Currency::parse(c).expect("currency")
}
fn manual() -> ManualDriver {
    ManualDriver::new(Arc::new(MemLedger::new()), vec![cur("USD"), cur("EUR")])
}
fn usd() -> Currency {
    cur("USD")
}

#[test]
fn lifecycle_records_every_step() {
    let d = manual();
    let id = d
        .authorize(Money(5000), usd(), "nocturne-order-1")
        .expect("auth");
    assert_eq!(d.payment(&id).expect("get").status(), Status::Pending);
    d.capture(&id, Money(5000), usd(), "teller-0042")
        .expect("capture");
    let p = d.payment(&id).expect("get");
    assert_eq!(
        (p.status(), p.captured(), p.operator_ref()),
        (Status::Captured, Money(5000), Some("teller-0042"))
    );
    d.refund(&id, Money(2000), usd()).expect("partial");
    assert_eq!(
        d.payment(&id).expect("get").status(),
        Status::PartiallyRefunded
    );
    d.refund(&id, Money(3000), usd()).expect("rest");
    let p = d.payment(&id).expect("get");
    assert_eq!((p.status(), p.refunded()), (Status::Refunded, Money(5000)));
    assert_eq!(
        d.refund(&id, Money(1), usd()).map_err(|e| e.code),
        Err(codes::ILLEGAL)
    );
}

/// (captured, refund sequence, first refused refund index and its code)
type Case = (i64, &'static [i64], Option<(usize, &'static str)>);

#[test]
fn refunds_never_exceed_captured() {
    let cases: &[Case] = &[
        (1000, &[1000], None),
        (1000, &[400, 600], None),
        (1000, &[400, 601], Some((1, codes::OVER_REFUND))),
        (1000, &[1001], Some((0, codes::OVER_REFUND))),
        (1000, &[1, 1, 998, 1], Some((3, codes::ILLEGAL))),
        (1000, &[0], Some((0, codes::INVALID_AMOUNT))),
        (1000, &[-5], Some((0, codes::INVALID_AMOUNT))),
        (1000, &[500, i64::MAX], Some((1, codes::INVALID_AMOUNT))),
    ];
    for (captured, seq, refuse) in cases {
        let d = manual();
        let id = d.authorize(Money(*captured), usd(), "o").expect("auth");
        d.capture(&id, Money(*captured), usd(), "op")
            .expect("capture");
        for (i, cents) in seq.iter().enumerate() {
            let before = d.payment(&id).expect("get");
            let r = d.refund(&id, Money(*cents), usd());
            match refuse {
                Some((at, code)) if *at == i => {
                    assert_eq!(r.map_err(|e| e.code), Err(*code), "{seq:?}");
                    assert_eq!(
                        d.payment(&id).expect("get"),
                        before,
                        "refused refund changed state"
                    );
                    break;
                }
                _ => r.expect("refund"),
            }
            let p = d.payment(&id).expect("get");
            assert!(p.refunded() <= p.captured(), "{seq:?}");
        }
    }
}

#[test]
fn currency_and_amount_guards() {
    let d = manual();
    let gbp = cur("GBP");
    assert_eq!(
        d.authorize(Money(100), gbp, "o").map_err(|e| e.code),
        Err(codes::UNSUPPORTED)
    );
    assert_eq!(
        d.authorize(Money(0), usd(), "o").map_err(|e| e.code),
        Err(codes::INVALID_AMOUNT)
    );
    let id = d.authorize(Money(100), usd(), "o").expect("auth");
    let eur = cur("EUR");
    assert_eq!(
        d.capture(&id, Money(100), eur, "op").map_err(|e| e.code),
        Err(codes::CURRENCY_MISMATCH)
    );
    assert_eq!(
        d.payment(&id).expect("get").status(),
        Status::Pending,
        "refused capture stays pending"
    );
    assert_eq!(
        d.capture(&id, Money(101), usd(), "op").map_err(|e| e.code),
        Err(codes::OVER_CAPTURE)
    );
    d.capture(&id, Money(60), usd(), "op")
        .expect("partial capture");
    assert_eq!(
        d.refund(&id, Money(10), eur).map_err(|e| e.code),
        Err(codes::CURRENCY_MISMATCH)
    );
    assert_eq!(
        d.refund(&id, Money(61), usd()).map_err(|e| e.code),
        Err(codes::OVER_REFUND)
    );
    let ghost = PaymentId("manual_999".into());
    assert_eq!(d.void(&ghost).map_err(|e| e.code), Err(codes::NOT_FOUND));
}
