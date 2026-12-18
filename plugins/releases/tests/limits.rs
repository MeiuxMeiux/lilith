//! R1/R6 (SECURITY-REVIEW-2): refused codes are charged per client and refill; good
//! codes cost nothing; grant mints are hard-capped per hour with no row past the cap.

use crate::common;

use std::net::SocketAddr;
use std::sync::atomic::AtomicI64;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use common::{shelf, store, walled, Manual};
use lilith_plugin_releases::{
    Error, LocalFiles, Releases, Shelf, GRANTS_PER_HOUR, STRIKES, STRIKE_REFILL_MS,
};
use lilith_sdk::Plugin;
use lilith_store::Store;
use tower::ServiceExt;

async fn unlock(app: &axum::Router, ip: &str, code: &str) -> (StatusCode, Option<String>) {
    let mut req = Request::post("/unlock")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(format!("code={code}")))
        .unwrap();
    let peer: SocketAddr = format!("{ip}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(peer));
    let res = app.clone().oneshot(req).await.unwrap();
    let retry = res.headers().get(header::RETRY_AFTER);
    (res.status(), retry.map(|v| v.to_str().unwrap().to_string()))
}

fn grants(st: &Store) -> usize {
    let n = st.read(|c| c.all::<(i64,)>("SELECT count(*) FROM releases_grants", ()));
    usize::try_from(n.unwrap()[0].0).unwrap()
}

fn app(s: &Shelf) -> axum::Router {
    let dir = std::env::temp_dir().join("releases-limits-unused");
    Releases::new(s.clone(), LocalFiles::new(dir))
        .routes()
        .unwrap()
}

#[tokio::test]
async fn refused_codes_cost_strikes_that_refill_and_good_codes_cost_nothing() {
    let (s, clock) = shelf("limits-strikes");
    let good = s.mint_code("tester").unwrap();
    let app = app(&s);
    for _ in 0..STRIKES {
        assert_eq!(
            unlock(&app, "203.0.113.7", "WRONG").await.0,
            StatusCode::FORBIDDEN
        );
    }
    let (st, retry) = unlock(&app, "203.0.113.7", &good).await;
    assert_eq!(
        st,
        StatusCode::TOO_MANY_REQUESTS,
        "out of strikes, even with a good code"
    );
    assert_eq!(retry.as_deref(), Some("10"));
    assert_eq!(unlock(&app, "198.51.100.9", &good).await.0, StatusCode::OK);
    clock.advance(STRIKE_REFILL_MS);
    assert_eq!(
        unlock(&app, "203.0.113.7", &good).await.0,
        StatusCode::OK,
        "one back"
    );
    for _ in 0..50 {
        assert_eq!(unlock(&app, "203.0.113.7", &good).await.0, StatusCode::OK);
    }
}

#[tokio::test]
async fn the_hourly_grant_cap_is_hard_and_writes_no_row_past_it() {
    let st = store("limits-cap");
    let clock = Manual(Arc::new(AtomicI64::new(1_700_000_000_000)));
    let c = clock.clone();
    let s = Shelf::new(walled(&st), Arc::new(move || c.now()));
    let good = s.mint_code("tester").unwrap();
    for _ in 0..GRANTS_PER_HOUR {
        assert!(s.unlock(&good).unwrap().is_some());
    }
    assert_eq!(grants(&st), GRANTS_PER_HOUR as usize);
    assert!(matches!(s.unlock(&good), Err(Error::Saturated(n)) if n >= 1));
    let (code, retry) = unlock(&app(&s), "198.51.100.9", &good).await;
    assert_eq!(code, StatusCode::TOO_MANY_REQUESTS);
    let secs: u64 = retry.expect("Retry-After").parse().unwrap();
    assert!((1..=3600).contains(&secs), "{secs}");
    assert_eq!(grants(&st), GRANTS_PER_HOUR as usize, "no row past the cap");
    assert!(
        s.unlock("WRONG").unwrap().is_none(),
        "a bad code is still just refused"
    );
    clock.advance(i64::try_from(secs).unwrap() * 1000);
    assert!(s.unlock(&good).unwrap().is_some(), "next hour mints again");
}
