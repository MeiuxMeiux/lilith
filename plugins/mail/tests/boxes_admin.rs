//! DS-70 mailboxes admin API (`/admin/boxes/*`): make an address, list its threads, open
//! one, reply. The reply only lands in the outbox; with test mode on the drain holds it
//! (not allowlisted), so nothing reaches egress. Writes need CSRF; roles are live.

use crate::common;
mod sendas_fx;

use common::admin::{admin_of, run, user};
use mail::admin::{Op, PERM_ADDRESSES};
use mail::boxes::scope::{ADDRESSES, READ, REPLY};
use sendas_fx::*;
use serde_json::json;

const STAFF: &[&str] = &[ADDRESSES, READ, REPLY];

#[test]
fn create_address_then_reply_to_a_booking_lands_held_in_the_outbox() {
    let fx = fx();
    test_mode(&fx, true);
    let a = admin_of(&fx.sealer);
    let g = user(STAFF, false);
    let body = json!({ "local_part": "Gigs", "display_name": "Gigs", "mode": "inbox" });
    assert_eq!(
        run(&fx, &a, &g, Op::BoxAddressCreate, false, body.clone()).status,
        403
    );
    let r = run(&fx, &a, &g, Op::BoxAddressCreate, true, body.clone());
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        run(&fx, &a, &g, Op::BoxAddressCreate, true, body).status,
        409
    );
    let list = run(&fx, &a, &g, Op::BoxAddresses, false, json!(null)).body;
    assert_eq!(
        (list["domain"].as_str(), list["test_mode"].as_bool()),
        (Some("nocturne.example"), Some(true))
    );
    let gigs = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["local_part"] == "gigs");
    assert_eq!(gigs.unwrap()["id"], r.body["id"]);

    post(
        &fx,
        &to("first.json", "bookings@nocturne.example", "pid-1"),
        0,
    );
    let ops = Op::BoxThreads {
        address: None,
        before: None,
    };
    let threads = run(&fx, &a, &g, ops, false, json!(null)).body;
    let t = &threads["items"][0];
    assert_eq!(
        (t["unread"].as_i64(), t["count"].as_i64()),
        (Some(1), Some(1)),
        "{threads}"
    );
    assert!(
        t["counterpart"].as_str().unwrap().contains("***"),
        "masked without the perm"
    );
    let tid = t["id"].as_i64().unwrap();
    let one = run(&fx, &a, &g, Op::BoxThread(tid), false, json!(null));
    assert_eq!(one.body["messages"][0]["direction"], "in", "{:?}", one.body);

    let reply = json!({ "idem_key": "r-1", "text": "Friday works." });
    assert_eq!(
        run(&fx, &a, &g, Op::BoxReply(tid), false, reply.clone()).status,
        403
    );
    let r = run(&fx, &a, &g, Op::BoxReply(tid), true, reply);
    assert_eq!(
        (r.status, r.body["status"].as_str()),
        (200, Some("held")),
        "test mode holds at the door, so the reply already says so: {:?}",
        r.body
    );
    let d = sendas_fx::run(&fx);
    assert_eq!(d.sent, 0, "{d:?}");
    assert!(
        fx.egress.seen.lock().unwrap().is_empty(),
        "nothing outbound"
    );
    let one = run(&fx, &a, &g, Op::BoxThread(tid), false, json!(null)).body;
    let out = &one["messages"][1];
    assert_eq!(
        (out["direction"].as_str(), out["status"].as_str()),
        (Some("out"), Some("held"))
    );
    assert_eq!(one["state"], "open");
}

#[test]
fn compose_update_and_forward_are_checked() {
    let fx = fx();
    test_mode(&fx, true);
    let a = admin_of(&fx.sealer);
    let g = user(&[ADDRESSES, READ, REPLY, PERM_ADDRESSES], false);
    let bad =
        json!({ "idem_key": "c-1", "address_id": 1, "to": "x", "subject": "Hi", "text": "Yo" });
    assert_eq!(run(&fx, &a, &g, Op::BoxCompose, true, bad).status, 422);
    let ok =
        json!({ "idem_key": "c-2", "address_id": 1, "to": ALLOWED, "subject": "Hi", "text": "Yo" });
    assert_eq!(
        run(&fx, &a, &g, Op::BoxCompose, true, ok).body["status"],
        "queued"
    );
    let up = json!({ "mode": "both", "signature": "DJ\nbookings" });
    assert_eq!(
        run(&fx, &a, &g, Op::BoxAddressUpdate(1), true, up).status,
        200
    );
    assert_eq!(
        run(&fx, &a, &g, Op::BoxAddressUpdate(99), true, json!({})).status,
        404
    );
    let bad = json!({ "mode": "everything" });
    assert_eq!(
        run(&fx, &a, &g, Op::BoxAddressUpdate(1), true, bad).status,
        422
    );
    let f = json!({ "target": "Keeper@Nocturne-Team.example" });
    let r = run(&fx, &a, &g, Op::BoxForwardAdd(1), true, f);
    assert_eq!(r.body["verified"], false, "{:?}", r.body);
    let list = run(&fx, &a, &g, Op::BoxAddresses, false, json!(null)).body;
    let b = &list["items"][0];
    assert_eq!(
        (b["mode"].as_str(), b["forwards"][0]["target"].as_str()),
        (Some("both"), Some(ALLOWED))
    );
    // Roles are live: a reader cannot create, a member sees nothing.
    let reader = user(&[READ], false);
    let body = json!({ "local_part": "x", "mode": "inbox" });
    assert_eq!(
        run(&fx, &a, &reader, Op::BoxAddressCreate, true, body).status,
        403
    );
    let member = user(&[], false);
    let r = run(&fx, &a, &member, Op::BoxAddresses, false, json!(null));
    assert_eq!(r.status, 403);
}
