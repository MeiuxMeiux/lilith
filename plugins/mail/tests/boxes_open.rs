//! DS-72 mail on a fresh install: the product domain is seeded from config (never over an
//! owner's value), a compose (a booking reply) opens a thread, a reply works in it, and
//! the booker's answer joins it. Test mode holds every row: nothing reaches egress.

use crate::common;
mod sendas_fx;

use common::admin::{admin_of, run, user};
use common::Fx;
use mail::admin::{Admin, Op};
use mail::boxes::scope::{ADDRESSES, READ, REPLY};
use sendas_fx::{post, rows, test_mode, to};
use serde_json::{json, Value};

const STAFF: &[&str] = &[ADDRESSES, READ, REPLY];
const BOOKER: &str = "booker@guests.example";

fn threads(fx: &Fx, a: &Admin<'_>) -> Value {
    let op = Op::BoxThreads {
        address: None,
        before: None,
    };
    run(fx, a, &user(STAFF, false), op, false, json!(null)).body
}

#[test]
fn fresh_install_address_compose_reply_and_answer_share_one_thread() {
    let fx = Fx::new();
    test_mode(&fx, true);
    let (a, g) = (admin_of(&fx.sealer), user(STAFF, false));
    let body = json!({ "local_part": "gigs", "display_name": "Gigs", "mode": "inbox" });
    let id = run(&fx, &a, &g, Op::BoxAddressCreate, true, body).body["id"].clone();
    let list = run(&fx, &a, &g, Op::BoxAddresses, false, json!(null)).body;
    assert_eq!(list["domain"], "nocturne.example", "seeded from config");

    let c = json!({ "idem_key": "b-1", "address_id": id, "to": BOOKER,
        "subject": "Your booking, Dec 12", "text": "Confirmed." });
    let r = run(&fx, &a, &g, Op::BoxCompose, true, c.clone());
    assert_eq!(
        (r.status, r.body["status"].as_str()),
        (200, Some("held")),
        "test mode holds at the door: {r:?}"
    );
    assert_eq!(
        run(&fx, &a, &g, Op::BoxCompose, true, c).body["id"],
        r.body["id"]
    );
    let t = threads(&fx, &a);
    assert_eq!(t["items"].as_array().unwrap().len(), 1, "{t}");
    let tid = t["items"][0]["id"].as_i64().unwrap();
    let one = run(&fx, &a, &g, Op::BoxThread(tid), false, json!(null)).body;
    assert_eq!(
        (
            one["state"].as_str(),
            one["messages"][0]["direction"].as_str()
        ),
        (Some("open"), Some("out")),
        "{one}"
    );

    let rep = json!({ "idem_key": "r-1", "text": "One more thing." });
    let r = run(&fx, &a, &g, Op::BoxReply(tid), true, rep);
    assert_eq!(
        r.status, 200,
        "a thread the owner started takes a reply: {r:?}"
    );

    let mut v = to("first.json", "gigs@nocturne.example", "pid-ans");
    v["FromFull"] = json!({ "Email": BOOKER, "Name": "Booker" });
    v["Subject"] = "Re: Your booking, Dec 12".into();
    v["Headers"] = json!([]);
    post(&fx, &v, 10);
    let t = threads(&fx, &a);
    assert_eq!(
        t["items"].as_array().unwrap().len(),
        1,
        "the answer joins: {t}"
    );
    let one = run(&fx, &a, &g, Op::BoxThread(tid), false, json!(null)).body;
    assert_eq!(one["messages"].as_array().unwrap().len(), 3, "{one}");

    let d = sendas_fx::run(&fx);
    assert_eq!(d.sent, 0, "both were held at the door: {d:?}");
    let held = "SELECT count(*) FROM mail_outbox WHERE status = 'held'";
    assert_eq!(
        fx.store.read(|c| c.all::<(i64,)>(held, [])).unwrap()[0].0,
        2
    );
    assert!(
        fx.egress.seen.lock().unwrap().is_empty(),
        "nothing outbound"
    );
}

#[test]
fn an_owner_domain_is_never_overwritten_and_localhost_never_seeded() {
    let fx = Fx::new();
    let g = user(STAFF, false);
    let local = Admin::new(
        &fx.sealer,
        "no-reply@localhost",
        "localhost",
        "http://l/p/mail",
    );
    run(&fx, &local, &g, Op::BoxAddresses, false, json!(null));
    let none: Vec<(String,)> = rows(
        &fx,
        "SELECT value FROM mail_settings WHERE key = 'boxes.domain'",
    );
    assert!(none.is_empty());
    sendas_fx::sql(
        &fx,
        "INSERT INTO mail_settings (key, value, updated_ms)
        VALUES ('boxes.domain', 'owner.example', 1)",
    );
    let a = admin_of(&fx.sealer);
    let list = run(&fx, &a, &g, Op::BoxAddresses, false, json!(null)).body;
    assert_eq!(list["domain"], "owner.example");
}
