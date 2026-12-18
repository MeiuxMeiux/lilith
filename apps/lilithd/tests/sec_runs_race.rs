//! DD-17 (threat: capacity races): twelve members hold on a three-seat run at once, on a
//! multi-thread runtime through the real host. Exactly the free seats (three less any the
//! crew cap takes) win, the rest are
//! refused with a 4xx (never a 5xx), the store has three live seats and the public
//! count says none are left. A second burst on the full run adds nothing.
#![cfg(all(
    feature = "household",
    feature = "waivers",
    feature = "runs",
    feature = "crew"
))]

#[path = "sec_runs_kit/mod.rs"]
mod kit;
use crate::rig;

use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use kit::{boot, kid, open_run, user};
use rig::Rig;
use tower::ServiceExt;

const SEATS: i64 = 3;
const RUSH: usize = 12;

async fn burst(r: &Rig, run: &str, who: &[(rig::Who, String)]) -> Vec<(u16, String)> {
    let mut set = tokio::task::JoinSet::new();
    for (w, dep) in who {
        let req = Request::builder()
            .method("POST")
            .uri(format!("/p/runs/api/runs/{run}/hold"))
            .header("cookie", w.cookie())
            .header("x-csrf-token", &w.issued.csrf)
            .header("content-type", "application/json")
            .body(Body::from(format!(r#"{{"dependent":"{dep}"}}"#)))
            .unwrap();
        let app = r.app.clone();
        set.spawn(async move {
            let res = app.oneshot(req).await.unwrap();
            let code = res.status().as_u16();
            let body = res.into_body().collect().await.unwrap().to_bytes();
            (code, String::from_utf8_lossy(&body).to_string())
        });
    }
    let mut codes = Vec::new();
    while let Some(j) = set.join_next().await {
        let (code, body) = j.unwrap();
        assert!(
            code == 200 || code / 100 == 4,
            "hold under race: {code} {body}"
        );
        codes.push((code, body));
    }
    codes
}

fn live(r: &Rig, run: &str) -> i64 {
    let q = "SELECT COUNT(*) FROM runs_seats WHERE run_id = ?1 AND state IN ('held', 'pending_checks', 'confirmed')";
    let st = &r.booted.state.store;
    st.read(|c| Ok(c.one::<(i64,)>(q, [run])?.0)).unwrap()
}

async fn seats_left(r: &Rig, run: &str) -> i64 {
    let (_, _, t) = r
        .call("GET", &format!("/p/runs/api/runs/{run}"), None, false, None)
        .await;
    let v = rig::parse(&t);
    let n = v["data"]["seats_left"]
        .as_i64()
        .or(v["seats_left"].as_i64());
    n.unwrap_or_else(|| panic!("no seats_left: {t}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn twelve_holds_never_oversell_a_small_run() {
    let r = boot();
    let owner = r.owner();
    let run = open_run(&r, &owner, SEATS).await;
    let mut who = Vec::new();
    for i in 0..RUSH {
        let w = user(&r, &owner, &format!("Nocturne Rush {i}"), "member");
        let dep = kid(&r, &w, "Nocturne-race").await;
        who.push((w, dep));
    }
    let left = seats_left(&r, &run).await;
    assert!((1..=SEATS).contains(&left), "crew may take seats: {left}");
    let codes = burst(&r, &run, &who).await;
    let won = codes.iter().filter(|c| c.0 == 200).count() as i64;
    assert_eq!(won, left, "winners: {codes:?}");
    assert_eq!(live(&r, &run), left, "store seats");
    let (code, _, t) = r
        .call("GET", &format!("/p/runs/api/runs/{run}"), None, false, None)
        .await;
    assert!(code == 200 && t.contains("\"seats_left\":0"), "{t}");

    let again = burst(&r, &run, &who).await;
    assert!(
        again.iter().all(|c| c.0 != 200),
        "full run took more: {again:?}"
    );
    assert_eq!(live(&r, &run), left, "no oversell after a second burst");
}
