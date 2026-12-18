//! W5-09b `/admin/a2p` on the live app (`--features sms`): 404 while the plugin is off,
//! `sms.manage` read live (member/support 403, a demoted admin 403 at once), the strict
//! CSP with no native select/checkbox/radio or inline script/style, the "$0 cap" notice,
//! approve needs the CSRF field and a fresh step-up, run is keeper only while nothing is
//! wired, and on the fake provider a submission shows its masked resource and audit row.
#![cfg(feature = "sms")]

use crate::rig;
use crate::sms_kit;

use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use lilith_auth::rbac;
use lilith_plugin_sms::FakeA2p;
use lilithd::audit::ChainHook;
use lilithd::sms_wizard::PAGE;
#[path = "sms_wizard_kit/mod.rs"]
mod kit;
use kit::{events, form, plan_brand, settings};
use sms_kit::member;

#[tokio::test(flavor = "multi_thread")]
async fn a2p_screen_gate_csp_step_up_and_fake_run() {
    let r = rig::rig();
    let owner = r.owner();
    assert_eq!(
        r.call("GET", PAGE, Some(&owner), false, None).await.0,
        404,
        "plugin off"
    );
    r.booted.state.plugins.enable("sms").unwrap();
    settings(&r);
    // After enable: granting sms.manage rotates sessions that predate it.
    let admin = member(&r, &owner, "Nocturne Admin", "admin");
    assert_eq!(r.call("GET", PAGE, None, false, None).await.0, 401);
    for role in ["member", "support"] {
        let w = member(&r, &owner, &format!("Nocturne {role}"), role);
        assert_eq!(
            r.call("GET", PAGE, Some(&w), false, None).await.0,
            403,
            "{role}"
        );
    }

    let (code, res, html) = r.call("GET", PAGE, Some(&admin), false, None).await;
    assert_eq!(code, 200, "{html}");
    let csp = res.headers()["content-security-policy"].to_str().unwrap();
    assert!(
        !csp.contains("unsafe-inline") && !csp.contains("unsafe-eval"),
        "{csp}"
    );
    for bad in [
        "<select", "checkbox", "radio", "<script", "style=", "<style",
    ] {
        assert!(!html.contains(bad), "native/inline {bad:?}");
    }
    assert!(html.contains("cap is $0.00"), "$0 cap notice: {html}");
    assert!(html.contains("not planned") && html.contains("step-up"));

    let hash = plan_brand(&r);
    let html = r.call("GET", PAGE, Some(&admin), false, None).await.2;
    assert!(html.contains("POST /a2p/brands") && html.contains("Nocturne Labs LLC"));
    assert!(
        html.contains("Approve plan") && html.contains(" once"),
        "cost line"
    );
    assert!(
        !html.contains("acct-nocturne"),
        "pinned account never shown"
    );

    // CSRF field first, then step-up: neither approves.
    let up = r.step_up(&admin);
    let approve = "/admin/a2p/approve";
    assert_eq!(
        r.send(form(approve, &up, "nope", &hash)).await.0,
        403,
        "csrf"
    );
    let (c, _, html) = r
        .send(form(approve, &admin, &admin.issued.csrf, &hash))
        .await;
    assert_eq!(c, 403, "no step-up");
    assert!(html.contains("passkey step-up in the last 5 minutes"));
    assert_eq!(events(&r, "approved"), 0);
    let (c, res, _) = r.send(form(approve, &up, &up.issued.csrf, &hash)).await;
    assert_eq!(c, 303);
    assert_eq!(res.headers()["location"], "/admin/a2p?r=approved");
    assert_eq!(events(&r, "approved"), 1);

    // Nothing wired: Submit is disabled and the route says keeper only.
    let html = r.call("GET", PAGE, Some(&up), false, None).await.2;
    assert!(html.contains("disabled>Submit"), "{html}");
    let (c, _, html) = r
        .send(form("/admin/a2p/run", &up, &up.issued.csrf, &hash))
        .await;
    assert_eq!(c, 409);
    assert!(html.contains("keeper only"));

    // The fake provider: submitted, resource masked, audit row shown.
    let fake = Arc::new(FakeA2p::new("acct-nocturne"));
    let app = kit::fake_app(&r, fake.clone());
    let req = form("/admin/a2p/run", &up, &up.issued.csrf, &hash);
    assert_eq!(kit::send(&app, req).await.0, 303);
    assert_eq!(fake.calls().len(), 1);
    let page = Request::get(PAGE).header("cookie", up.cookie());
    let html = kit::send(&app, page.body(Body::empty()).unwrap()).await.1;
    assert!(html.contains("Submitted: resource") && html.contains("sms.a2p_executed"));

    // RBAC is read live: demote the admin and the next request is refused.
    rbac::in_tx(&r.booted.state.store, |c| {
        rbac::set_role(c, &ChainHook, owner.user, admin.user, "member")
    })
    .unwrap();
    assert_eq!(
        r.call("GET", PAGE, Some(&up), false, None).await.0,
        403,
        "demoted"
    );
}
