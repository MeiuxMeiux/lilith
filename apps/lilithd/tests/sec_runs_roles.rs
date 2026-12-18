//! DD-17 (threat: role escalation, helper -> medical): the seeded staff roles
//! (dispatcher, supervisor, helper) on a host with all four plugins.
//! - A helper crewed on a run sees names + headcount only (no allergy flag, no contact),
//!   is refused every supervisor write, every sealed/staff household route, crew
//!   assignment (self-promotion to lead) and a role change, even after step-up.
//! - A helper is refused the manifest of a run they do not crew.
//! - The dispatcher never reads medical detail.
#![cfg(all(
    feature = "household",
    feature = "waivers",
    feature = "runs",
    feature = "crew"
))]

#[path = "sec_runs_kit/mod.rs"]
mod kit;
#[path = "sec_runs_kit/roles.rs"]
mod roles;

use kit::{boot, crew, hold, kid, ok, open_run, user};
use roles::{denied, ROLES};

#[tokio::test]
async fn a_helper_never_climbs_to_medical() {
    let r = boot();
    let owner = r.owner();
    let st = &r.booted.state;
    lilithd::wire::magic::seed_staff_roles(st, owner.user, ROLES).unwrap();
    let helper = user(&r, &owner, "Hal Nocturne", "helper");
    let disp = user(&r, &owner, "Dee Nocturne", "dispatcher");
    let a = user(&r, &owner, "Ada Nocturne", "member");
    let dep = kid(&r, &a, "Nocturne-helper-canary").await;
    let c = r#"{"name":"Cy Nocturne","phone":"+15550199","relation":"aunt"}"#;
    ok(&r, "POST", "/p/household/api/contacts", &a, Some(c), 200).await;
    let run = open_run(&r, &owner, 10).await;
    let seat = hold(&r, &a, &run, &dep).await;
    let paid = format!("/p/runs/api/admin/seats/{seat}/paid");
    let cash = r#"{"method":"cash","cents":10000,"note":"Nocturne desk"}"#;
    ok(&r, "POST", &paid, &owner, Some(cash), 200).await;
    let over = format!("/p/runs/api/admin/seats/{seat}/override");
    ok(
        &r,
        "POST",
        &over,
        &owner,
        Some(r#"{"reason":"Nocturne desk override"}"#),
        200,
    )
    .await;
    crew(&r, &owner, &run, &helper.user.to_string(), "crew").await; // "crew" = helper view

    let man = format!("/p/runs/api/day/runs/{run}/manifest");
    let (code, _, t) = r.call("GET", &man, Some(&helper), false, None).await;
    assert_eq!(code, 200, "helper reads the helper manifest: {t}");
    assert!(t.contains("Nocturne Kid"), "names: {t}");
    for leak in ["+15550199", "Cy Nocturne", "helper-canary", "\"allergy\""] {
        assert!(!t.contains(leak), "helper manifest shows {leak}: {t}");
    }

    let op = r#""client":"c1","key":"k1""#;
    let day = format!("/p/runs/api/day/runs/{run}");
    let writes = [
        (
            format!("{day}/checks"),
            format!(r#"{{"dependent":"{dep}","leg":"out","dir":"in",{op}}}"#),
        ),
        (
            format!("{day}/checkout"),
            format!(r#"{{"dependent":"{dep}","leg":"out","pickup":"x","code":"0000"}}"#),
        ),
        (
            format!("{day}/incidents"),
            format!(r#"{{"kind":"injury","note":"n","at":1,{op}}}"#),
        ),
    ];
    for (url, body) in &writes {
        denied(&r, &helper, "POST", url, body).await;
    }
    let med = format!("/p/household/api/admin/dependents/{dep}/medical");
    let reason = r#"{"reason":"allergy check before the run"}"#;
    for who in [&helper, &disp] {
        denied(&r, who, "POST", &med, reason).await;
        denied(
            &r,
            who,
            "GET",
            &format!("/p/household/api/admin/access?subject={dep}"),
            "{}",
        )
        .await;
        denied(&r, who, "POST", "/p/household/api/admin/purge", "{}").await;
    }
    denied(
        &r,
        &helper,
        "GET",
        "/p/household/api/admin/households",
        "{}",
    )
    .await;
    let verify = format!(r#"{{"dependent":"{dep}","code":"000000"}}"#);
    denied(
        &r,
        &helper,
        "POST",
        "/p/household/api/admin/pickups/verify",
        &verify,
    )
    .await;

    let me = helper.user.to_string();
    let promote = format!(r#"{{"member":"{me}","role":"lead"}}"#);
    denied(
        &r,
        &helper,
        "POST",
        &format!("/p/crew/api/runs/{run}/crew"),
        &promote,
    )
    .await;
    let mem = r#"{"name":"Hal Again","tier":"adult","user":"x"}"#;
    denied(&r, &helper, "POST", "/p/crew/api/members", mem).await;
    let up = r.step_up(&helper);
    let role = format!("/admin/api/users/{me}/role");
    for to in ["admin", "owner", "supervisor", "dispatcher"] {
        denied(&r, &up, "PUT", &role, &format!(r#"{{"role":"{to}"}}"#)).await;
    }

    let other = open_run(&r, &owner, 5).await;
    let (code, _, t) = r
        .call(
            "GET",
            &format!("/p/runs/api/day/runs/{other}/manifest"),
            Some(&helper),
            false,
            None,
        )
        .await;
    assert!(
        matches!(code, 403 | 404),
        "uncrewed run manifest: {code} {t}"
    );
    let (code, _, t) = r.call("GET", &man, Some(&helper), false, None).await;
    assert!(
        code == 200 && !t.contains("\"allergy\""),
        "still helper view: {t}"
    );
}
