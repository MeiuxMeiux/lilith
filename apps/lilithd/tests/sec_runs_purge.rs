//! NIGHT-LILITH-04 (gap G3): retention purge proven at the host, over HTTP. Household A
//! (a child with a sealed note, a seat, a waiver check) is due at season end; household B
//! changed after it. The owner purges: A's note is gone from every read, the guardian's
//! own export, the admin reason-read and every byte under the data dir; ids, the seat and
//! B's note stay.
#![cfg(all(
    feature = "household",
    feature = "waivers",
    feature = "runs",
    feature = "crew"
))]

#[path = "sec_runs_kit/mod.rs"]
mod kit;
use crate::rig;

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kit::{boot, hold, kid, ok, open_run, user};
use rig::parse;

const GONE: &str = "Nocturne-purge-canary-a41c";
const KEPT: &str = "Nocturne-kept-canary-b52d";

fn on_disk(dir: &Path, needle: &[u8], out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            on_disk(&p, needle, out);
        } else if std::fs::read(&p).is_ok_and(|b| b.windows(needle.len()).any(|w| w == needle)) {
            out.push(p.display().to_string());
        }
    }
}

fn now_ms() -> i64 {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(d.as_millis()).unwrap()
}

#[tokio::test]
async fn season_purge_clears_the_due_household_only() {
    let r = boot();
    let owner = r.owner();
    let a = user(&r, &owner, "Ada Nocturne", "member");
    let b = user(&r, &owner, "Bea Nocturne", "member");
    let dep = kid(&r, &a, GONE).await;
    let run = open_run(&r, &owner, 10).await;
    let seat = hold(&r, &a, &run, &dep).await;
    let check = format!("/p/runs/api/admin/seats/{seat}/checks/waiver");
    let (code, _, t) = r
        .call("POST", &check, Some(&owner), true, Some(r#"{"ok":true}"#))
        .await;
    assert!(code < 500, "waiver check: {code} {t}");

    tokio::time::sleep(Duration::from_millis(20)).await;
    let end = format!(r#"{{"season_end_ms":{}}}"#, now_ms());
    ok(
        &r,
        "PUT",
        "/p/household/api/admin/settings",
        &owner,
        Some(&end),
        200,
    )
    .await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    let kept = kid(&r, &b, KEPT).await;

    let t = ok(&r, "GET", "/p/household/api/export", &a, None, 200).await;
    assert!(
        t.contains(GONE),
        "control: the note is there before the purge"
    );
    let t = ok(
        &r,
        "POST",
        "/p/household/api/admin/purge",
        &owner,
        None,
        200,
    )
    .await;
    assert!(parse(&t)["purged"].as_u64().unwrap() >= 1, "{t}");

    let mut reads = vec![
        ("/p/household/api/me".to_string(), &a),
        ("/p/household/api/export".into(), &a),
        ("/p/runs/api/me/seats".into(), &a),
        ("/p/household/api/admin/households".into(), &owner),
        (format!("/p/runs/api/admin/runs/{run}/board"), &owner),
        (format!("/p/runs/api/admin/runs/{run}/board.csv"), &owner),
        (format!("/p/runs/api/day/runs/{run}/manifest"), &owner),
        (format!("/p/runs/api/runs/{run}"), &a),
    ];
    for k in ["runs", "paid", "checks", "waivers", "waitlist"] {
        reads.push((format!("/p/runs/api/admin/reports/{k}"), &owner));
    }
    for (url, who) in &reads {
        let (code, _, t) = r.call("GET", url, Some(who), false, None).await;
        assert!(code < 500, "{url}: {code} {t}");
        assert!(!t.contains(GONE), "{url} still holds the purged note: {t}");
    }
    let reason = r#"{"reason":"allergy check before the Nocturne run"}"#;
    let med = format!("/p/household/api/admin/dependents/{dep}/medical");
    let (_, _, t) = r.call("POST", &med, Some(&owner), true, Some(reason)).await;
    assert!(!t.contains(GONE), "admin read after purge: {t}");
    let mut hits = Vec::new();
    on_disk(r.dir.path(), GONE.as_bytes(), &mut hits);
    assert!(hits.is_empty(), "purged note on disk: {hits:?}");

    // Ids and the seat stay; the other household is untouched.
    let t = ok(&r, "GET", "/p/household/api/export", &a, None, 200).await;
    assert!(t.contains(&dep), "the dependent id stays: {t}");
    let t = ok(&r, "GET", "/p/runs/api/me/seats", &a, None, 200).await;
    assert!(t.contains(&seat), "the seat stays: {t}");
    let t = ok(&r, "GET", "/p/household/api/export", &b, None, 200).await;
    assert!(
        t.contains(KEPT) && t.contains(&kept),
        "B keeps its note: {t}"
    );
}
