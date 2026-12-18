//! M8-03a: templates through the M8-01 outbox (missing variable -> row held, never
//! sent) and escaping of hostile values in HTML, subject and links.

use crate::common;

use std::collections::BTreeMap;

use common::{block_on, mailer, Fx, NOW};
use mail::send::{drain, outbox, Limits, Status, Stream};
use mail::templates::{queue, Envelope, Queued, Theme, WELCOME};

fn vars(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn env(key: &str) -> Envelope {
    Envelope {
        idem_key: key.into(),
        stream: Stream::Transactional,
        to: "reader@nocturne.example".into(),
        from: "hello@nocturne.example".into(),
        theme: Theme::Dark,
    }
}

#[test]
fn missing_variable_holds_the_row_and_never_sends() {
    let fx = Fx::new();
    let m = mailer();
    let q = queue(
        &fx.ctx(),
        &fx.sealer,
        &m,
        WELCOME,
        &vars(&[("name", "Rowan")]),
        &env("w-1"),
        NOW,
    )
    .unwrap();
    let Queued::Held { id, reason } = q else {
        panic!("expected held, got {q:?}")
    };
    assert!(
        id > 0 && reason.contains("missing required variable 'confirm_url'"),
        "{reason}"
    );
    let held = outbox::status(&fx.ctx(), "w-1").unwrap();
    assert_eq!(held, Some(Status::Held));
    let d = block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    assert_eq!(d.sent, 0, "{d:?}");
    assert!(
        fx.egress.seen.lock().unwrap().is_empty(),
        "held row reached egress"
    );
    let row: Vec<(String,)> = fx
        .store
        .read(|c| c.all("SELECT last_error FROM mail_outbox WHERE id = 1", []))
        .unwrap();
    assert_eq!(row[0].0, reason);
    let ctx = fx.ctx();
    let again = queue(&ctx, &fx.sealer, &m, WELCOME, &vars(&[]), &env("w-1"), NOW).unwrap();
    assert!(
        matches!(again, Queued::Held { id: 1, .. }),
        "idempotent: {again:?}"
    );
}

#[test]
fn complete_variables_queue_rendered_html_and_text() {
    let fx = Fx::new();
    let v = vars(&[
        ("name", "Rowan"),
        ("confirm_url", "https://nocturne.example/c/1"),
    ]);
    let q = queue(
        &fx.ctx(),
        &fx.sealer,
        &mailer(),
        WELCOME,
        &v,
        &env("w-2"),
        NOW,
    )
    .unwrap();
    assert!(matches!(q, Queued::Queued(e) if e.created), "{q:?}");
    let row: Vec<(String, String, Option<String>)> = fx
        .store
        .read(|c| c.all("SELECT subject, text_body, html_body FROM mail_outbox", []))
        .unwrap();
    let (subject, text, html) = &row[0];
    assert_eq!(subject, "Welcome to Nocturne, Rowan");
    assert!(
        text.contains("Confirm email: https://nocturne.example/c/1"),
        "{text}"
    );
    assert!(html
        .as_deref()
        .unwrap()
        .contains("href=\"https://nocturne.example/c/1\""));
}

#[test]
fn values_are_escaped_in_html_and_literal_in_text() {
    let payload = "<script>alert(1)</script>\"'&";
    let v = vars(&[
        ("name", payload),
        ("confirm_url", "https://nocturne.example/c?a=1&b=2"),
    ]);
    let r = mailer().render(WELCOME, &v, Theme::Light).unwrap();
    assert!(!r.html.contains("<script"), "{}", r.html);
    assert!(r.html.contains("&lt;script&gt;alert(1)&lt;"));
    assert!(r.html.contains("a=1&amp;b=2"));
    assert!(
        r.text.contains(payload),
        "text/plain keeps the value as typed"
    );
    assert!(r.subject.contains(payload));
}

#[test]
fn subject_is_one_header_line() {
    let v = vars(&[
        ("name", "Rowan\r\nBcc: x@nocturne.example"),
        ("confirm_url", "https://n.example/c"),
    ]);
    let r = mailer().render(WELCOME, &v, Theme::Dark).unwrap();
    assert!(!r.subject.contains(['\r', '\n']), "{:?}", r.subject);
}

#[test]
fn link_values_cannot_break_out_of_the_attribute() {
    let url = "https://nocturne.example/\"><script>x</script>";
    let v = vars(&[("name", "R"), ("confirm_url", url)]);
    let r = mailer().render(WELCOME, &v, Theme::Dark).unwrap();
    assert!(!r.html.contains("<script"), "{}", r.html);
    assert!(r
        .html
        .contains("href=\"https://nocturne.example/&quot;&gt;&lt;script&gt;"));
    assert!(r.text.contains(url), "text twin keeps the link as typed");
}
