//! M8-05a admin API: masked addresses, inbox read, deliverability without egress.

use crate::common;

use common::admin::{admin_of, run, user, ALL};
use common::{Fx, MemSealer};
use mail::admin::{Op, PERM_ADDRESSES, PERM_VIEW};
use serde_json::json;

fn compose_body(key: &str, to: &str) -> serde_json::Value {
    json!({ "idem_key": key, "to": to, "subject": "Nocturne", "text": "Hi." })
}

fn inbound(fx: &Fx) {
    let q = "INSERT INTO mail_inbox (provider_id, from_addr, to_addr, subject, text_body,
             html_text, received_ms) VALUES ('p1', 'reader@nocturne.example',
             'hello@nocturne.example', 'Question', 'Plain text', 'html as text', 1)";
    fx.store.write(|c| c.execute(q, [])).unwrap();
}

#[test]
fn addresses_masked_by_default_full_only_with_perm() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    inbound(&fx);
    let a = admin_of(&s);
    run(
        &fx,
        &a,
        &user(ALL, false),
        Op::Compose,
        true,
        compose_body("k6", "reader@nocturne.example"),
    );
    let plain = user(&[PERM_VIEW], false);
    let list = run(
        &fx,
        &a,
        &plain,
        Op::InboxList { before: None },
        false,
        json!(null),
    );
    let item = &list.body["items"][0];
    assert_eq!(
        (item["from"].as_str(), item["to"].as_str()),
        (Some("r***@n***"), Some("h***@n***"))
    );
    let one = run(&fx, &a, &plain, Op::InboxRead(1), false, json!(null));
    assert_eq!(one.body["from"], "r***@n***");
    assert_eq!(one.body["text"], "Plain text");
    let out = run(&fx, &a, &plain, Op::Outbox, false, json!(null));
    assert_eq!(out.body["items"][0]["to"], "***");
    assert!(
        !out.body.to_string().contains("reader@"),
        "no plaintext without the perm"
    );
    let full = user(&[PERM_VIEW, PERM_ADDRESSES], false);
    let one = run(&fx, &a, &full, Op::InboxRead(1), false, json!(null));
    assert_eq!(one.body["from"], "reader@nocturne.example");
    let out = run(&fx, &a, &full, Op::Outbox, false, json!(null));
    assert_eq!(
        out.body["items"][0]["to"], "reader@nocturne.example",
        "opened via Sealer"
    );
}

#[test]
fn deliverability_is_instructions_only_with_zero_egress() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let r = run(
        &fx,
        &admin_of(&s),
        &user(&[PERM_VIEW], false),
        Op::Deliverability,
        false,
        json!(null),
    );
    assert_eq!(r.status, 200);
    let ids: Vec<_> = r.body["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].clone())
        .collect();
    assert_eq!(
        ids,
        [
            json!("spf"),
            json!("dkim"),
            json!("return_path"),
            json!("dmarc")
        ]
    );
    assert!(r.body["checks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["state"] == "unverified"));
    assert_eq!(
        fx.egress.seen.lock().unwrap().len(),
        0,
        "no egress call (no DNS, no API)"
    );
    assert!(
        fx.audit.0.lock().unwrap().is_empty(),
        "no capability use at all"
    );
}
