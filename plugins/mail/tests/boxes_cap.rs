//! Inbound bodies up to 16 MB reach the runner; bigger gets 413. Event hooks keep 512 KB.

use crate::common;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use mail::hooks::{router, Reply, Window, BODY_CAP, INBOUND_CAP};
use tower::ServiceExt;

fn status(kind: &str, len: usize) -> StatusCode {
    let r = router(
        Some(Arc::new(|_| Reply::Accepted)),
        Arc::new(Window::default()),
    );
    let req = Request::post(format!("/hooks/s3cret/{kind}"))
        .body(Body::from(vec![b' '; len]))
        .unwrap();
    common::block_on(r.oneshot(req)).unwrap().status()
}

#[test]
fn inbound_cap_is_16_mb_and_events_stay_small() {
    assert_eq!(INBOUND_CAP, 16 * 1024 * 1024);
    assert_eq!(status("inbound", BODY_CAP + 1), StatusCode::OK);
    assert_eq!(status("inbound", INBOUND_CAP), StatusCode::OK);
    assert_eq!(
        status("inbound", INBOUND_CAP + 1),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(
        status("events", BODY_CAP + 1),
        StatusCode::PAYLOAD_TOO_LARGE
    );
}
