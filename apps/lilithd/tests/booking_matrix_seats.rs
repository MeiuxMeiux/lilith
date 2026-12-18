//! BK-10 S2 through lilithd: a kids trip with 10 seats. Ten holds fill it, the 11th
//! hold is refused and joins the waitlist behind nobody, a 12th queues behind it; one
//! cancel offers the freed seat to the oldest entry only (FIFO), who takes it through
//! the normal hold path, and the run is full again with the 12th still waiting.
#![cfg(all(
    feature = "household",
    feature = "waivers",
    feature = "runs",
    feature = "crew"
))]

#[path = "sec_runs_kit/mod.rs"]
mod kit;
use crate::rig;

use kit::{boot, crew, hold, kid, ok, open_run, user};
use rig::parse;

fn state(r: &rig::Rig, entry: &str) -> String {
    let q = "SELECT state FROM runs_waitlist WHERE id = ?1";
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(String,)>(q, [entry])).unwrap().0
}

fn held(r: &rig::Rig, run: &str) -> i64 {
    let q = "SELECT COUNT(*) FROM runs_seats WHERE run_id = ?1 AND state != 'cancelled'";
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(i64,)>(q, [run])).unwrap().0
}

#[tokio::test]
async fn s2_ten_seats_eleventh_waits_a_cancel_offers_the_oldest() {
    let r = boot();
    let owner = r.owner();
    let run = open_run(&r, &owner, 12).await; // 2 crew adults sit too: 10 for kids
    let aide = user(&r, &owner, "Nocturne Aide", "member");
    crew(&r, &owner, &run, &aide.user.to_string(), "crew").await; // 2 adults x 8 = 16 > 10
    let mom = user(&r, &owner, "Nocturne Parent", "member");
    let mut kids = Vec::new();
    for i in 0..12 {
        kids.push(kid(&r, &mom, &format!("note {i}")).await);
    }
    let mut seats = Vec::new();
    for k in &kids[..10] {
        seats.push(hold(&r, &mom, &run, k).await);
    }
    assert_eq!(held(&r, &run), 10);
    let url = format!("/p/runs/api/runs/{run}/hold");
    let body = format!(r#"{{"dependent":"{}"}}"#, kids[10]);
    let (c, _, t) = r.call("POST", &url, Some(&mom), true, Some(&body)).await;
    assert!((400..500).contains(&c), "the 11th hold is refused: {c} {t}");

    let wait = format!("/p/runs/api/runs/{run}/waitlist");
    let mut entries = Vec::new();
    for k in &kids[10..] {
        let b = format!(r#"{{"dependent":"{k}"}}"#);
        let t = ok(&r, "POST", &wait, &mom, Some(&b), 200).await;
        entries.push(parse(&t)["data"].as_str().unwrap().to_string());
    }
    assert_eq!(
        (state(&r, &entries[0]), state(&r, &entries[1])),
        ("waiting".into(), "waiting".into())
    );

    let cancel = format!("/p/runs/api/seats/{}/cancel", seats[3]);
    ok(&r, "POST", &cancel, &mom, Some("{}"), 200).await;
    assert_eq!(
        state(&r, &entries[0]),
        "offered",
        "the oldest gets the seat"
    );
    assert_eq!(
        state(&r, &entries[1]),
        "waiting",
        "FIFO: the next one keeps waiting"
    );

    let take = format!("/p/runs/api/waitlist/{}/accept", entries[0]);
    let b = format!(r#"{{"dependent":"{}"}}"#, kids[10]);
    ok(&r, "POST", &take, &mom, Some(&b), 200).await;
    assert_eq!(state(&r, &entries[0]), "taken");
    assert_eq!(
        held(&r, &run),
        10,
        "full again, capacity counted in the database"
    );
}
