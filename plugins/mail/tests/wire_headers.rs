//! M8-04c: list headers reach the wire as Postmark `Headers`, the unsubscribe token is
//! never stored, and header injection (CR/LF, unlisted names) is refused.

use crate::common;

use common::{block_on, msg, Fx, NOW};
use lilith_store::params;
use mail::lists::Lists;
use mail::send::{drain, enqueue, outbox, Limits, Status, Stream, Unsub};

const BASE: &str = "https://nocturne.example/p/mail";

fn unsub() -> Unsub {
    Unsub {
        base: BASE.into(),
        sub_id: 7,
        list_id: 2,
    }
}

fn body(fx: &Fx, i: usize) -> serde_json::Value {
    let seen = fx.egress.seen.lock().unwrap();
    serde_json::from_slice(seen[i].body.as_deref().unwrap()).unwrap()
}

#[test]
fn list_unsubscribe_and_post_reach_the_wire_token_rebuilt_at_send() {
    let fx = Fx::new();
    let mut m = msg("news-1", Stream::Transactional);
    m.headers = vec![(
        "List-Id".into(),
        "Nocturne news <news.nocturne.example>".into(),
    )];
    m.unsub = Some(unsub());
    enqueue(&fx.ctx(), &fx.sealer, &m, NOW).unwrap();
    let token = Lists::new(&fx.sealer).unsubscribe_token(7, 2);
    let q = "SELECT quote(headers_json) || quote(unsub_base) FROM mail_outbox";
    let stored: Vec<(String,)> = fx.store.read(|c| c.all(q, [])).unwrap();
    assert!(!stored[0].0.contains(&token), "token stored: {stored:?}");

    let d = block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    assert_eq!(d.sent, 1, "{d:?}");
    let b = body(&fx, 0);
    assert_eq!(b["To"], "reader@nocturne.example");
    let want = serde_json::json!([
        {"Name": "List-Id", "Value": "Nocturne news <news.nocturne.example>"},
        {"Name": "List-Unsubscribe", "Value": format!("<{BASE}/lists/unsubscribe/{token}>")},
        {"Name": "List-Unsubscribe-Post", "Value": "List-Unsubscribe=One-Click"},
    ]);
    assert_eq!(b["Headers"], want);
}

#[test]
fn plain_message_sends_no_headers_field() {
    let fx = Fx::new();
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("p-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    assert!(body(&fx, 0).get("Headers").is_none());
}

#[test]
fn header_injection_and_unlisted_names_are_refused_at_enqueue() {
    let fx = Fx::new();
    let bad: [(&str, &str); 5] = [
        ("List-Id", "news\r\nBcc: all@nocturne.example"),
        ("List-Id", "news\nBcc: all@nocturne.example"),
        ("List-Id\r\nBcc", "x"),
        ("Bcc", "all@nocturne.example"),
        // The token-bearing pair only ever comes from `unsub`, never stored.
        ("List-Unsubscribe", "<https://nocturne.example/x>"),
    ];
    for (i, (n, v)) in bad.into_iter().enumerate() {
        let mut m = msg(&format!("bad-{i}"), Stream::Transactional);
        m.headers = vec![(n.into(), v.into())];
        assert!(
            enqueue(&fx.ctx(), &fx.sealer, &m, NOW).is_err(),
            "{n:?}: {v:?}"
        );
    }
    for base in [
        "https://nocturne.example/p\r\nBcc: x",
        "http://nocturne.example/p",
    ] {
        let mut m = msg("bad-base", Stream::Transactional);
        m.unsub = Some(Unsub {
            base: base.into(),
            ..unsub()
        });
        assert!(enqueue(&fx.ctx(), &fx.sealer, &m, NOW).is_err(), "{base:?}");
    }
    let n: Vec<(i64,)> = fx
        .store
        .read(|c| c.all("SELECT COUNT(*) FROM mail_outbox", []))
        .unwrap();
    assert_eq!(n[0].0, 0, "nothing queued");
}

#[test]
fn a_tampered_stored_header_fails_the_row_and_never_reaches_egress() {
    let fx = Fx::new();
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("t-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    let evil = r#"[["List-Id","x\r\nBcc: all@nocturne.example"]]"#;
    let q = "UPDATE mail_outbox SET headers_json = ?1 WHERE idem_key = 't-1'";
    fx.store.write(|c| c.execute(q, params![evil])).unwrap();
    let d = block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    assert_eq!((d.sent, d.failed), (0, 1), "{d:?}");
    assert!(fx.egress.seen.lock().unwrap().is_empty());
    let st = outbox::status(&fx.ctx(), "t-1").unwrap();
    assert_eq!(st, Some(Status::Failed));
}
