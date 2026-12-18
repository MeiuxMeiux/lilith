//! K1-08b cap raise path: owner + fresh step-up only; admin lowers; agents never.
//! Temp-dir product only (the rig); no real cap is raised anywhere.

use crate::rig;

use axum::body::Body;
use axum::http::Request;
use lilith_auth::rbac;
use lilith_auth::webauthn::SignIn;
use lilith_store::Ulid;
use lilithd::audit::ChainHook;
use rig::{parse, rig, Rig, Who};

const URL: &str = "/admin/api/budgets/nocturne.mail";
const RAISE: &str = r#"{"period":"month","cap_micros":5000000}"#;

fn admin(r: &Rig, owner: &Who, name: &str) -> Who {
    let st = &r.booted.state;
    let user = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, name, "admin")
    })
    .unwrap();
    let issued = st
        .sessions
        .sign_in(
            &st.store,
            SignIn {
                user,
                passkey: Ulid::new(),
            },
            "test",
            None,
        )
        .unwrap();
    Who { user, issued }
}

fn caps_rows(r: &Rig) -> Vec<(i64, String)> {
    let q = "SELECT cap_micros, set_by FROM ledger_caps WHERE scope = 'nocturne.mail' ORDER BY seq";
    r.booted.state.store.read(|c| c.all(q, [])).unwrap()
}

fn last_audit(r: &Rig) -> (String, String, String) {
    let q = "SELECT actor, target, data FROM audit_log WHERE action = 'budget.cap_set'
             ORDER BY seq DESC LIMIT 1";
    r.booted.state.store.read(|c| c.one(q, [])).unwrap()
}

#[tokio::test]
async fn raise_needs_owner_and_fresh_step_up() {
    let r = rig();
    let o = r.owner();
    let (code, _, body) = r.call("PUT", URL, Some(&o), true, Some(RAISE)).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (401, Some("step_up_required"))
    );

    let a = r.step_up(&admin(&r, &o, "Nocturne Admin"));
    let (code, _, body) = r.call("PUT", URL, Some(&a), true, Some(RAISE)).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (403, Some("owner_only"))
    );

    let stale = r.step_up(&o);
    let back = "UPDATE sessions SET step_up_ms = step_up_ms - 360000 WHERE id = ?1";
    let id = stale.issued.id;
    r.booted
        .state
        .store
        .write(|c| c.execute(back, [id]).map(|_| ()))
        .unwrap();
    let (code, _, _) = r.call("PUT", URL, Some(&stale), true, Some(RAISE)).await;
    assert_eq!(code, 401, "stale step-up");
    assert!(caps_rows(&r).is_empty(), "no refused raise wrote a row");

    let fresh = r.step_up(&stale);
    let mut req = Request::builder().method("PUT").uri(URL);
    req = req
        .header("cookie", fresh.cookie())
        .header("x-csrf-token", &fresh.issued.csrf);
    req = req.header("content-type", "application/json");
    req = req.header("authorization", "Bearer lla_nocturne_agent");
    let (code, _, _) = r.send(req.body(Body::from(RAISE)).unwrap()).await;
    assert_eq!(code, 403, "agent credential");

    let (code, _, body) = r.call("PUT", URL, Some(&fresh), true, Some(RAISE)).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(parse(&body)["cap_micros"], 5_000_000);
    assert_eq!(caps_rows(&r), vec![(5_000_000, o.user.to_string())]);
    let (actor, target, data) = last_audit(&r);
    assert_eq!(
        (actor, target),
        (o.user.to_string(), "nocturne.mail".to_string())
    );
    let d = parse(&data);
    assert_eq!(
        (d["old"].as_u64(), d["new"].as_u64()),
        (Some(0), Some(5_000_000))
    );

    let a = admin(&r, &o, "Nocturne Admin Two");
    let lower = Some(r#"{"period":"month","cap_micros":1000000}"#);
    let (code, _, body) = r.call("PUT", URL, Some(&a), true, lower).await;
    assert_eq!(code, 200, "admin lowers without step-up: {body}");
    let rows = caps_rows(&r);
    assert_eq!(rows.len(), 2, "append-only: a new row, the old one kept");
    assert_eq!(rows[1], (1_000_000, a.user.to_string()));
    let (actor, _, data) = last_audit(&r);
    let d = parse(&data);
    assert_eq!(actor, a.user.to_string());
    assert_eq!(
        (d["old"].as_u64(), d["new"].as_u64()),
        (Some(5_000_000), Some(1_000_000))
    );
}
