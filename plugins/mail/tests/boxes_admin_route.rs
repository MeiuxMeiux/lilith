//! DS-70: every `/admin/boxes/*` route reaches the host runner as its admin `Op`.

use crate::common;

use mail::admin::Op;
use serde_json::json;

#[test]
fn routes_map_to_box_ops() {
    use axum::body::Body;
    use axum::http::Request;
    use lilith_sdk::Plugin;
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;
    let seen: Arc<Mutex<Vec<Op>>> = Arc::default();
    let sn = seen.clone();
    let r = mail::Mail::default()
        .with_admin(move |c| {
            sn.lock().unwrap().push(c.op);
            mail::admin::Reply::ok(json!({}))
        })
        .routes()
        .unwrap();
    let go = |m: &str, p: &str| {
        let req = Request::builder()
            .method(m)
            .uri(p)
            .body(Body::empty())
            .unwrap();
        common::block_on(r.clone().oneshot(req))
            .unwrap()
            .status()
            .as_u16()
    };
    assert_eq!(go("GET", "/admin/boxes/addresses"), 200);
    go("POST", "/admin/boxes/addresses");
    go("POST", "/admin/boxes/addresses/3");
    go("POST", "/admin/boxes/addresses/3/forwards");
    go("GET", "/admin/boxes/threads?address=2&before=125");
    go("GET", "/admin/boxes/threads/7");
    go("POST", "/admin/boxes/threads/7/reply");
    go("POST", "/admin/boxes/compose");
    let want = vec![
        Op::BoxAddresses,
        Op::BoxAddressCreate,
        Op::BoxAddressUpdate(3),
        Op::BoxForwardAdd(3),
        Op::BoxThreads {
            address: Some(2),
            before: Some(125),
        },
        Op::BoxThread(7),
        Op::BoxReply(7),
        Op::BoxCompose,
    ];
    assert_eq!(*seen.lock().unwrap(), want);
}
