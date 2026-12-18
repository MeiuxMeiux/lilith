//! DD-17 (threat: sealed data leaking): a dependent's medical note is sealed through the
//! vault. Its canary never appears in any member read, export, staff list, board, CSV,
//! report, day-of manifest, access log, error body, or any byte under the data dir
//! (database, WAL, snapshots, logs). Sanctioned paths (positive controls): the guardian's
//! own export, and an admin read with a typed reason, which is logged.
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

use kit::{boot, hold, kid, ok, open_run, user};
use rig::parse;

const CANARY: &str = "Nocturne-canary-7f3a";

fn files_holding(dir: &Path, needle: &[u8], out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files_holding(&p, needle, out);
        } else if let Ok(b) = std::fs::read(&p) {
            if b.windows(needle.len()).any(|w| w == needle) {
                out.push(p.display().to_string());
            }
        }
    }
}

#[tokio::test]
async fn the_sealed_note_never_leaves_its_seal() {
    let r = boot();
    let owner = r.owner();
    let a = user(&r, &owner, "Ada Nocturne", "member");
    let support = user(&r, &owner, "Sam Nocturne", "support");
    let dep = kid(&r, &a, CANARY).await;
    let run = open_run(&r, &owner, 10).await;
    hold(&r, &a, &run, &dep).await;

    let mut reads = vec![
        ("/p/household/api/me".to_string(), &a),
        ("/p/runs/api/me/seats".into(), &a),
        ("/p/household/api/admin/households".into(), &owner),
        ("/p/household/api/admin/households".into(), &support),
        (
            format!("/p/household/api/admin/access?subject={dep}"),
            &owner,
        ),
        (format!("/p/runs/api/admin/runs/{run}/board"), &owner),
        (format!("/p/runs/api/admin/runs/{run}/board.csv"), &owner),
        (format!("/p/runs/api/day/runs/{run}/manifest"), &owner),
        ("/p/runs/api/day/runs?date=2031-06-06".into(), &owner),
        (format!("/p/runs/api/runs/{run}"), &a),
        ("/p/crew/api/roster".into(), &owner),
    ];
    for k in [
        "runs", "revenue", "paid", "balances", "checks", "waivers", "waitlist",
    ] {
        reads.push((format!("/p/runs/api/admin/reports/{k}"), &owner));
    }
    for (url, who) in &reads {
        let (code, _, t) = r.call("GET", url, Some(who), false, None).await;
        assert!(code < 500, "{url}: {code} {t}");
        assert!(!t.contains(CANARY), "{url} leaks the sealed note: {t}");
    }

    // Errors on the sealed path: short reason, wrong role, unknown id, garbage body.
    let med = format!("/p/household/api/admin/dependents/{dep}/medical");
    let tries = [
        (&owner, med.as_str(), r#"{"reason":"why"}"#),
        (
            &support,
            med.as_str(),
            r#"{"reason":"pickup question tonight"}"#,
        ),
        (&a, med.as_str(), r#"{"reason":"pickup question tonight"}"#),
        (
            &owner,
            "/p/household/api/admin/dependents/nope/medical",
            r#"{"reason":"pickup question"}"#,
        ),
        (&owner, med.as_str(), r#"{"reason":12}"#),
    ];
    for (who, url, body) in tries {
        let (code, _, t) = r.call("POST", url, Some(who), true, Some(body)).await;
        assert!(code / 100 == 4, "{url} {body}: {code} {t}");
        assert!(!t.contains(CANARY), "error body leaks: {t}");
    }

    let mut hits = Vec::new();
    files_holding(r.dir.path(), CANARY.as_bytes(), &mut hits);
    assert!(hits.is_empty(), "plaintext canary on disk: {hits:?}");

    let t = ok(&r, "GET", "/p/household/api/export", &a, None, 200).await;
    assert!(
        t.contains(CANARY),
        "the guardian's own export carries their note: {t}"
    );
    let good = r#"{"reason":"allergy check before the Nocturne run"}"#;
    let t = ok(&r, "POST", &med, &owner, Some(good), 200).await;
    assert_eq!(
        parse(&t)["notes"],
        CANARY,
        "admin with a reason reads it: {t}"
    );
    let log = format!("/p/household/api/admin/access?subject={dep}");
    let (_, _, t) = r.call("GET", &log, Some(&owner), false, None).await;
    assert!(
        t.contains("medical.read") && !t.contains(CANARY),
        "read logged: {t}"
    );
}
