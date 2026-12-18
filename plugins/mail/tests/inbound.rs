//! M8-02 inbound: text part kept, HTML part reduced to plain text server-side; no
//! script, handler or `javascript:` URL survives, raw HTML is never stored.

use crate::common;

use common::{Fx, NOW};
use mail::hooks::{self, secret, strip, Call, Kind, Reply};

const XSS: &str = include_str!("fixtures/hooks/inbound_xss.json");

fn post(fx: &Fx, s: &str, body: &str) -> Reply {
    let call = Call {
        secret: s.into(),
        kind: Kind::Inbound,
        body: body.as_bytes().to_vec(),
    };
    hooks::handle(&fx.ctx(), &fx.sealer, &call, NOW)
}

type Row = (String, String, String, String);

fn inbox(fx: &Fx) -> Vec<Row> {
    let q = "SELECT from_addr, subject, text_body, html_text FROM mail_inbox";
    fx.store.read(|c| c.all(q, [])).unwrap()
}

#[test]
fn hostile_html_is_stored_as_plain_text_only() {
    let fx = Fx::new();
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    assert_eq!(post(&fx, &s, XSS), Reply::Accepted);
    let rows = inbox(&fx);
    assert_eq!(rows.len(), 1);
    let (from, subject, text, html_text) = &rows[0];
    let q = "SELECT provider_id FROM mail_inbox";
    let id: Vec<(String,)> = fx.store.read(|c| c.all(q, [])).unwrap();
    assert_eq!(id[0].0, "1nb0und-nocturne-0004");
    assert_eq!(from, "visitor@nocturne.example");
    assert_eq!(
        subject, "Question about  Nocturne",
        "control chars flattened"
    );
    assert_eq!(text, "Hello Nocturne team,\nHow do I export my notes?\n");
    assert_eq!(
        html_text,
        "Hello Nocturne team,\n\nHow do I export my notes?\n&lt;script&gt;alert(6)&lt;/script&gt; & thanks"
    );
    let all = format!("{rows:?}").to_ascii_lowercase();
    for bad in [
        "<script",
        "<",
        ">",
        "onerror",
        "onclick",
        "onload",
        "javascript:",
        "alert(1",
        "evil",
        "steal",
        "color:red",
    ] {
        assert!(!all.contains(bad), "{bad:?} survived: {all}");
    }
}

#[test]
fn inbound_retry_is_idempotent_and_needs_a_message_id() {
    let fx = Fx::new();
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    assert_eq!(post(&fx, &s, XSS), Reply::Accepted);
    assert_eq!(post(&fx, &s, XSS), Reply::Accepted);
    assert_eq!(inbox(&fx).len(), 1);
    assert_eq!(
        post(&fx, &s, r#"{"From":"a@nocturne.example"}"#),
        Reply::BadRequest
    );
    assert_eq!(post(&fx, "wrong", XSS), Reply::NotFound);
}

#[test]
fn strip_edge_cases() {
    let cases = [
        ("a < b &amp; c", "a &lt; b & c"),
        ("<p>one</p><p>two<br>three</p>", "one\n\ntwo\nthree"),
        ("<img src=\"a>b\" onerror='x'>ok", "ok"),
        ("<ScRiPt>bad()</sCrIpT >fine", "fine"),
        ("<style>unclosed", ""),
        (
            "&#60;b&#62; &#x26; &#0; &bogus;",
            "&#60;b&#62; & &#0; &bogus;",
        ),
        ("<a href=\"javascript:x\">link</a>", "link"),
    ];
    for (html, want) in cases {
        assert_eq!(strip::to_text(html), want, "{html}");
    }
}
