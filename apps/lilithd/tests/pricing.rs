//! W5-01b: the pricing plugin mounts at /p/pricing behind the kernel gate. Enabled, the
//! public quote matches the W5-01a golden and the kernel limiter answers 429; disabled,
//! every route is a 404 and no row is touched; re-enabled, the same book is back.
#![cfg(feature = "pricing")]

use crate::rig;

use rig::{parse, rig, Rig};
use serde_json::{json, Value};

const FIX: &str = "../../crates/lilith-pricing/tests/fixtures";

fn fixture(name: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIX)
        .join(name);
    std::fs::read_to_string(p).unwrap()
}

pub fn doc() -> String {
    let book: Value = parse(&fixture("nocturne_book.json"));
    let policy: Value = parse(&fixture("nocturne_policy.json"));
    json!({ "book": book, "policy": policy, "expires": { "NIGHT25": 1 } }).to_string()
}

fn rows(r: &Rig) -> i64 {
    let q = "SELECT COUNT(*) FROM pricing_books";
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
}

fn set(r: &Rig, on: bool) {
    let p = &r.booted.state.plugins;
    match on {
        true => p.enable("pricing").unwrap(),
        false => p.disable("pricing").unwrap(),
    }
}

#[tokio::test]
async fn golden_quote_disable_is_inert_and_reenable_keeps_rows() {
    let r = rig();
    let owner = r.owner();
    assert_eq!(
        r.call("GET", "/p/pricing/book", None, false, None).await.0,
        404
    );
    set(&r, true);
    let d = doc();
    let put = r.call("PUT", "/p/pricing/admin/book", Some(&owner), true, Some(&d));
    let (code, _, text) = put.await;
    assert_eq!(code, 200, "{text}");

    let req = fixture("nocturne_request.json");
    let quote = || r.call("POST", "/p/pricing/quote", None, false, Some(&req));
    let (code, _, text) = quote().await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(
        parse(&text)["quote"],
        parse(&fixture("nocturne_quote.json"))
    );
    let (code, _, text) = r.call("GET", "/p/pricing/book", None, false, None).await;
    assert_eq!((code, parse(&text)["revision"].clone()), (200, json!(1)));
    let before = rows(&r);

    set(&r, false);
    assert_eq!(quote().await.0, 404, "inert");
    assert_eq!(
        r.call("GET", "/p/pricing/book", None, false, None).await.0,
        404
    );
    let put = r.call("PUT", "/p/pricing/admin/book", Some(&owner), true, Some(&d));
    assert_eq!(put.await.0, 404);
    assert_eq!(rows(&r), before, "disable never deletes");

    set(&r, true);
    let (code, _, text) = r.call("GET", "/p/pricing/book", None, false, None).await;
    assert_eq!((code, parse(&text)["revision"].clone()), (200, json!(1)));
    assert_eq!(rows(&r), before, "same data");
}

#[tokio::test]
async fn quote_rate_limit_hits_and_probing_is_neutral() {
    let r = rig();
    let owner = r.owner();
    set(&r, true);
    let d = doc();
    let put = r.call("PUT", "/p/pricing/admin/book", Some(&owner), true, Some(&d));
    assert_eq!(put.await.0, 200);
    let ask = |c: &str| json!({ "lines": [{ "sku": "NOC-APP", "qty": 1 }], "coupons": [c] });
    let (unknown, expired) = (ask("NOPE99").to_string(), ask("NIGHT25").to_string());
    let a = r
        .call("POST", "/p/pricing/quote", None, false, Some(&unknown))
        .await;
    let b = r
        .call("POST", "/p/pricing/quote", None, false, Some(&expired))
        .await;
    assert_eq!((a.0, a.2.as_str()), (422, r#"{"error":"coupon.invalid"}"#));
    assert_eq!(
        (b.0, &b.2),
        (a.0, &a.2),
        "unknown and expired look the same"
    );

    let burst = lilithd::wire::pricing::QUOTE_LIMIT.burst;
    let mut limited = None;
    for _ in 0..burst {
        let (code, res, _) = r
            .call("POST", "/p/pricing/quote", None, false, Some(&unknown))
            .await;
        if code == 429 {
            limited = Some(res);
            break;
        }
    }
    let res = limited.expect("the kernel limiter answers 429 within one burst");
    assert!(res.headers().contains_key("retry-after"));
}
