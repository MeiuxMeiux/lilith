//! DD-17 (threat: IDOR on member routes): guardian B holds a valid session and CSRF
//! token and walks guardian A's ids through every member write and read. Every attempt
//! is refused (4xx, never 2xx/5xx) and A's rows are byte-for-byte unchanged.
#![cfg(all(
    feature = "household",
    feature = "waivers",
    feature = "runs",
    feature = "crew"
))]

#[path = "sec_runs_kit/mod.rs"]
mod kit;
use crate::rig;

use kit::{boot, hold, kid, ok, open_run, user};
use rig::{parse, Rig};

fn snapshot(r: &Rig) -> String {
    let q = "SELECT COALESCE(group_concat(x, '|'), '') FROM ( \
        SELECT id || hex(COALESCE(notes_sealed, '')) || updated AS x FROM household_dependents \
        UNION ALL SELECT id || name || phone || COALESCE(removed_at, '') FROM household_contacts \
        UNION ALL SELECT id || name || active || updated FROM household_pickups \
        UNION ALL SELECT id || state FROM runs_seats ORDER BY 1)";
    let st = &r.booted.state.store;
    st.read(|c| Ok(c.one::<(String,)>(q, ())?.0)).unwrap()
}

async fn refused(r: &Rig, m: &str, url: &str, w: &rig::Who, body: Option<&str>) {
    let (code, _, t) = r.call(m, url, Some(w), true, body).await;
    assert!(code / 100 == 4, "IDOR {m} {url} answered {code}: {t}");
}

#[tokio::test]
async fn guardian_b_never_touches_guardian_a() {
    let r = boot();
    let owner = r.owner();
    let a = user(&r, &owner, "Ada Nocturne", "member");
    let b = user(&r, &owner, "Bea Nocturne", "member");
    let kid_a = kid(&r, &a, "Nocturne-secret-A").await;
    let c = r#"{"name":"Cy Nocturne","phone":"+15550100","relation":"aunt"}"#;
    let t = ok(&r, "POST", "/p/household/api/contacts", &a, Some(c), 200).await;
    let contact = parse(&t)["id"].as_str().unwrap().to_string();
    let p = r#"{"name":"Pip Nocturne","relation":"uncle"}"#;
    let t = ok(&r, "POST", "/p/household/api/pickups", &a, Some(p), 200).await;
    let pickup = parse(&t)["id"].as_str().unwrap().to_string();
    let run = open_run(&r, &owner, 10).await;
    let seat = hold(&r, &a, &run, &kid_a).await;
    let before = snapshot(&r);

    let notes = format!("/p/household/api/dependents/{kid_a}/notes");
    refused(&r, "PUT", &notes, &b, Some(r#"{"notes":"overwritten"}"#)).await;
    refused(
        &r,
        "DELETE",
        &format!("/p/household/api/contacts/{contact}"),
        &b,
        None,
    )
    .await;
    let rev = format!("/p/household/api/pickups/{pickup}/revoke");
    refused(&r, "POST", &rev, &b, None).await;
    let holds = format!("/p/runs/api/runs/{run}/hold");
    let theirs = format!(r#"{{"dependent":"{kid_a}"}}"#);
    refused(&r, "POST", &holds, &b, Some(&theirs)).await;
    refused(
        &r,
        "POST",
        &format!("/p/runs/api/seats/{seat}/confirm"),
        &b,
        None,
    )
    .await;
    refused(
        &r,
        "POST",
        &format!("/p/runs/api/seats/{seat}/cancel"),
        &b,
        None,
    )
    .await;
    refused(
        &r,
        "POST",
        &format!("/p/runs/api/waitlist/{seat}/accept"),
        &b,
        None,
    )
    .await;

    for url in [
        "/p/household/api/me",
        "/p/household/api/export",
        "/p/runs/api/me/seats",
    ] {
        let (code, _, t) = r.call("GET", url, Some(&b), false, None).await;
        assert_eq!(code, 200, "{url}: {t}");
        for id in [&kid_a, &contact, &pickup, &seat] {
            assert!(!t.contains(id.as_str()), "{url} shows A's {id} to B: {t}");
        }
        assert!(
            !t.contains("Cy Nocturne") && !t.contains("Pip Nocturne"),
            "{url}: {t}"
        );
    }
    assert_eq!(before, snapshot(&r), "A's rows changed under B's attempts");
    let (code, _, t) = r
        .call("GET", "/p/runs/api/me/seats", Some(&a), false, None)
        .await;
    assert!(
        code == 200 && t.contains(&seat),
        "A still holds the seat: {t}"
    );
}
