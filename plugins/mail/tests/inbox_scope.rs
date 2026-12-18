//! Mailbox isolation (security pass 3): a per-address `mail.read` grant narrows the admin
//! inbox too, not only the threads. A scoped reader lists and opens only mail routed to
//! its addresses; another address's message is the same 404 as a missing one; mail routed
//! nowhere stays hidden from a scoped reader. No grant rows = every address.

mod boxes_fx;
use crate::common;

use boxes_fx::Bx;
use common::admin::{admin_of, run, FakeGate};
use mail::admin::{Op, Who, PERM_VIEW};
use mail::boxes::scope;
use serde_json::json;

fn reader(id: &str) -> FakeGate {
    let mut g = common::admin::user(&[PERM_VIEW], false);
    g.who = Who::User {
        id: id.into(),
        csrf_ok: false,
        stepped_up: false,
    };
    g
}

fn inbox_ids(bx: &Bx, g: &FakeGate) -> Vec<i64> {
    let a = admin_of(&bx.fx.sealer);
    let r = run(
        &bx.fx,
        &a,
        g,
        Op::InboxList { before: None },
        false,
        json!(null),
    );
    assert_eq!(r.status, 200, "{:?}", r.body);
    let items = r.body["items"].as_array().unwrap().clone();
    items.iter().map(|i| i["id"].as_i64().unwrap()).collect()
}

fn routed_to(bx: &Bx, local: &str) -> i64 {
    let q = format!(
        "SELECT m.inbox_id FROM mail_messages m JOIN mail_addresses a ON a.id = m.address_id
         WHERE a.local_part = '{local}'"
    );
    bx.rows::<(i64,)>(&q)[0].0
}

#[test]
fn a_press_only_reader_never_sees_bookings_mail() {
    let bx = Bx::new();
    bx.post("first.json", 0);
    bx.post("cc_route.json", 1);
    let bookings = routed_to(&bx, "bookings");
    let press = routed_to(&bx, "press");
    let all = reader("support-1");
    assert_eq!(
        inbox_ids(&bx, &all).len(),
        2,
        "no grant rows: every address"
    );

    let press_id = bx.rows::<(i64,)>("SELECT id FROM mail_addresses WHERE local_part = 'press'");
    scope::grant(&bx.ctx(), "support-1", scope::READ, press_id[0].0, 0).unwrap();
    assert_eq!(inbox_ids(&bx, &all), [press], "list narrowed");

    let a = admin_of(&bx.fx.sealer);
    let open = |id| run(&bx.fx, &a, &all, Op::InboxRead(id), false, json!(null));
    assert_eq!(open(press).status, 200);
    let other = open(bookings);
    let missing = open(9_999);
    assert_eq!((other.status, &other.body), (missing.status, &missing.body));
    assert_eq!(other.status, 404);

    // Another principal is untouched by support-1's grant.
    assert_eq!(inbox_ids(&bx, &reader("support-2")).len(), 2);
}

#[test]
fn mail_routed_nowhere_is_hidden_from_a_scoped_reader() {
    let bx = Bx::new();
    bx.post("first.json", 0);
    bx.sql(
        "INSERT INTO mail_inbox (provider_id, from_addr, to_addr, subject, text_body,
            html_text, received_ms) VALUES ('legacy-1', 'a@b.example', 'old@nocturne.example',
            'Legacy', 'old', '', 0)",
    );
    let g = reader("support-1");
    assert_eq!(inbox_ids(&bx, &g).len(), 2);
    let press = bx.rows::<(i64,)>("SELECT id FROM mail_addresses WHERE local_part = 'press'");
    scope::grant(&bx.ctx(), "support-1", scope::READ, press[0].0, 0).unwrap();
    assert!(inbox_ids(&bx, &g).is_empty(), "fail closed");
}
