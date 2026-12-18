//! List, label, remove: last-passkey refusal, session kill, live RBAC scoping, audit.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{middleware, Router};
use tower::ServiceExt;

use super::tests_rig::*;
use super::*;
use crate::session::http::{layer, RequireSession, SessionState};
use crate::session::{self, COOKIE};

#[test]
fn last_passkey_cannot_be_removed() {
    let r = rig();
    let p = r.passkey(r.editor, "only key");
    let (_, s) = r.stepped(r.editor, p);
    assert!(matches!(
        r.d.remove(&r.store, &r.audit, &s, p),
        Err(Error::LastPasskey)
    ));
    assert_eq!(Error::LastPasskey.status().1, "last_passkey");
    assert_eq!(r.d.list(&r.store, r.editor, r.editor).unwrap().len(), 1);
    assert!(r.events().is_empty());
}

async fn me(r: &Rig, token: &str) -> StatusCode {
    let st = SessionState {
        store: r.store.clone(),
        sessions: r.s.clone(),
    };
    let app = Router::new()
        .route("/me", get(|_: RequireSession| async { "ok" }))
        .layer(middleware::from_fn_with_state(st, layer));
    let req = Request::get("/me").header(header::COOKIE, format!("{COOKIE}={token}"));
    app.oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn removing_a_device_kills_its_sessions_now() {
    let r = rig();
    let (old, new) = (
        r.passkey(r.editor, "old phone"),
        r.passkey(r.editor, "laptop"),
    );
    let a = r.sign_in(r.editor, old);
    let b = r.sign_in(r.editor, new);
    let (_, s) = r.stepped(r.editor, new);
    assert_eq!(me(&r, &a.token).await, StatusCode::OK);
    assert_eq!(r.d.remove(&r.store, &r.audit, &s, old).unwrap(), 1);
    assert_eq!(me(&r, &a.token).await, StatusCode::UNAUTHORIZED);
    assert!(matches!(
        r.s.resolve(&r.store, &a.token),
        Err(session::Error::Unknown)
    ));
    r.s.resolve(&r.store, &b.token).unwrap();
    let left = r.d.list(&r.store, r.editor, r.editor).unwrap();
    assert_eq!(left.iter().map(|d| d.id).collect::<Vec<_>>(), vec![new]);
    let ev = Event::Removed {
        actor: r.editor,
        user: r.editor,
        device: old,
        sessions: 1,
    };
    assert_eq!(r.events(), vec![ev]);
    assert!(matches!(
        r.d.remove(&r.store, &r.audit, &s, old),
        Err(Error::UnknownDevice(_))
    ));
}

#[test]
fn remove_needs_fresh_step_up() {
    let r = rig();
    let (p1, p2) = (r.passkey(r.editor, "a"), r.passkey(r.editor, "b"));
    let s = r.plain(r.editor, p1);
    let e = r.d.remove(&r.store, &r.audit, &s, p2).unwrap_err();
    assert!(matches!(e, Error::StepUp));
    let res = e.into_response();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert!(res.headers().get(header::WWW_AUTHENTICATE).is_some());
    let (tok, _) = r.stepped(r.editor, p1);
    r.clock.advance(5 * MIN);
    let stale = r.s.resolve(&r.store, &tok).unwrap();
    assert!(matches!(
        r.d.remove(&r.store, &r.audit, &stale, p2),
        Err(Error::StepUp)
    ));
    assert_eq!(r.d.list(&r.store, r.editor, r.editor).unwrap().len(), 2);
}

#[test]
fn labels_are_audited_and_scoped() {
    let r = rig();
    let p = r.passkey(r.editor, "old");
    r.d.label(&r.store, &r.audit, r.editor, p, "  Nocturne phone ")
        .unwrap();
    let ev = Event::Labeled {
        actor: r.editor,
        device: p,
        from: "old".into(),
        to: "Nocturne phone".into(),
    };
    assert_eq!(r.events(), vec![ev]);
    assert_eq!(
        r.d.list(&r.store, r.editor, r.editor).unwrap()[0].label,
        "Nocturne phone"
    );
    for bad in ["", "   ", "a\nb", &"x".repeat(65)] {
        assert!(matches!(
            r.d.label(&r.store, &r.audit, r.editor, p, bad),
            Err(Error::BadLabel)
        ));
    }
    r.d.label(&r.store, &r.audit, r.admin, p, "by admin")
        .unwrap();
    assert_eq!(r.events().len(), 2);
}
