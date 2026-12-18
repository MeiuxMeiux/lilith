//! W5-02a routing: picks the first eligible provider, skips disabled/unconfigured/
//! incapable/wrong-currency ones, and lanes never mix.
use lilith_pay::*;
use std::sync::Arc;

/// A test-only driver: capability and currency set chosen per case. Does nothing.
#[derive(Debug)]
struct Stub(&'static str, Caps, Vec<Currency>);
impl Driver for Stub {
    fn slug(&self) -> &str {
        self.0
    }
    fn caps(&self) -> Caps {
        self.1
    }
    fn supports_currency(&self, c: Currency) -> bool {
        self.2.contains(&c)
    }
    fn authorize(&self, _: Money, _: Currency, _: &str) -> Result<PaymentId, PayError> {
        Err(PayError::new(codes::UNSUPPORTED, "stub"))
    }
    fn capture(&self, _: &PaymentId, _: Money, _: Currency, _: &str) -> Result<(), PayError> {
        Err(PayError::new(codes::UNSUPPORTED, "stub"))
    }
    fn void(&self, _: &PaymentId) -> Result<(), PayError> {
        Err(PayError::new(codes::UNSUPPORTED, "stub"))
    }
    fn refund(&self, _: &PaymentId, _: Money, _: Currency) -> Result<(), PayError> {
        Err(PayError::new(codes::UNSUPPORTED, "stub"))
    }
}

fn cur(c: &str) -> Currency {
    Currency::parse(c).expect("currency")
}
fn prov(id: &str, driver: &str, enabled: bool, cats: &[&str]) -> Provider {
    Provider {
        id: id.into(),
        driver: driver.into(),
        enabled,
        categories: cats.iter().map(|c| (*c).into()).collect(),
    }
}
const AUTH_ONLY: Caps = Caps {
    authorize: true,
    capture: false,
    void: false,
    refund: false,
    partial_refund: false,
};

/// Nocturne: "digital" lane prefers a stub that only takes EUR, then manual (USD).
fn router() -> Router {
    let ledger: Arc<dyn Ledger> = Arc::new(MemLedger::new());
    let matrix = Matrix::default()
        .lane("digital", &["eur_only", "off", "ghost", "manual_usd"])
        .lane("physical", &["manual_usd", "digital_only"])
        .lane("gift", &["auth_only"]);
    let mut r = Router::new(matrix);
    r.driver(Arc::new(ManualDriver::new(ledger, vec![cur("USD")])))
        .driver(Arc::new(Stub("euro", AUTH_ONLY, vec![cur("EUR")])))
        .provider(prov("eur_only", "euro", true, &["digital"]))
        .provider(prov("off", "manual", false, &["digital"]))
        .provider(prov("manual_usd", "manual", true, &["digital", "physical"]))
        .provider(prov("digital_only", "manual", true, &["digital"]))
        .provider(prov("auth_only", "euro", true, &["gift"]));
    r
}

#[test]
fn routing_table() {
    let r = router();
    let ok = Money(1500);
    // (category, op, currency, expected provider id or error code)
    let cases: &[(&str, Op, &str, Result<&str, &str>)] = &[
        ("digital", Op::Authorize, "EUR", Ok("eur_only")),
        ("digital", Op::Authorize, "USD", Ok("manual_usd")), // skips eur_only, off, ghost
        ("digital", Op::Refund, "EUR", Err(codes::NO_ROUTE)), // euro stub cannot refund
        ("digital", Op::Refund, "USD", Ok("manual_usd")),
        ("digital", Op::Authorize, "GBP", Err(codes::NO_ROUTE)),
        ("physical", Op::Authorize, "USD", Ok("manual_usd")),
        ("gift", Op::Authorize, "EUR", Ok("auth_only")),
        ("gift", Op::Capture, "EUR", Err(codes::NO_ROUTE)),
        ("unknown", Op::Authorize, "USD", Err(codes::NO_ROUTE)),
    ];
    for (cat, op, c, want) in cases {
        let got = r
            .route_op(cat, *op, ok, cur(c))
            .map(|p| p.id.as_str())
            .map_err(|e| e.code);
        assert_eq!(&got, want, "{cat} {op:?} {c}");
    }
}

#[test]
fn lanes_never_mix() {
    let r = router();
    // "digital_only" is in the physical lane but does not list physical: never chosen,
    // even when it is the only provider left that could take the currency.
    let mut only = Router::new(Matrix::default().lane("physical", &["digital_only"]));
    let ledger: Arc<dyn Ledger> = Arc::new(MemLedger::new());
    only.driver(Arc::new(ManualDriver::new(ledger, vec![cur("USD")])))
        .provider(prov("digital_only", "manual", true, &["digital"]));
    let e = only
        .route("physical", Money(1), cur("USD"))
        .expect_err("mixed lane");
    assert_eq!(e.code, codes::NO_ROUTE);
    // Property: for every lane and currency, the chosen provider lists that category.
    for cat in ["digital", "physical", "gift", "unknown"] {
        for c in ["USD", "EUR", "GBP"] {
            for op in [
                Op::Authorize,
                Op::Capture,
                Op::Void,
                Op::Refund,
                Op::PartialRefund,
            ] {
                if let Ok(p) = r.route_op(cat, op, Money(1), cur(c)) {
                    assert!(p.serves(cat) && p.enabled, "{} chosen for {cat}", p.id);
                }
            }
        }
    }
}

#[test]
fn bad_amount_and_driver_for_errors() {
    let r = router();
    for cents in [0, -1, i64::MIN] {
        let e = r
            .route("digital", Money(cents), cur("USD"))
            .expect_err("amount");
        assert_eq!(e.code, codes::INVALID_AMOUNT);
    }
    let code = |id: &str, op| r.driver_for(id, op).map(|_| ()).map_err(|e| e.code);
    assert_eq!(code("ghost", Op::Authorize), Err(codes::UNCONFIGURED));
    assert_eq!(code("off", Op::Authorize), Err(codes::DISABLED));
    assert_eq!(code("auth_only", Op::Void), Err(codes::UNSUPPORTED));
    assert_eq!(code("manual_usd", Op::Void), Ok(()));
    let mut lost = Router::new(Matrix::default());
    lost.provider(prov("p", "nodriver", true, &["digital"]));
    assert_eq!(
        lost.driver_for("p", Op::Authorize)
            .map(|_| ())
            .map_err(|e| e.code),
        Err(codes::UNCONFIGURED)
    );
}
