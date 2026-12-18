//! Create: caps are typed errors (never truncation), page_url is own-origin only.
use crate::common;
use common::*;
use lilith_plugin_tickets::{Error, NewTicket, Reporter, Status};

type Case = (&'static str, fn(&mut NewTicket), usize);

#[test]
fn creates_with_next_number_and_status_new() {
    let b = book("create-ok");
    let t1 = b.create(&new_ticket()).unwrap();
    let t2 = b.create(&new_ticket()).unwrap();
    assert_eq!((t1.number, t2.number), (1, 2));
    assert_eq!(t1.status, Status::New);
    assert_eq!(t1.title, new_ticket().title);
    assert_eq!(b.events(&t1.id).unwrap()[0].kind, "created");
}

#[test]
fn caps_refuse_exactly_over_the_limit_and_never_truncate() {
    let b = book("create-caps");
    let mut t = new_ticket();
    t.title = "n".repeat(120);
    t.body = "o".repeat(8000);
    t.user_agent = "u".repeat(300);
    assert_eq!(b.create(&t).unwrap().title.len(), 120);
    let cases: [Case; 3] = [
        ("title", |t| t.title = "n".repeat(121), 120),
        ("body", |t| t.body = "o".repeat(8001), 8000),
        ("user_agent", |t| t.user_agent = "u".repeat(301), 300),
    ];
    for (field, f, max) in cases {
        let mut t = new_ticket();
        f(&mut t);
        match b.create(&t) {
            Err(Error::TooLong {
                field: g, max: m, ..
            }) => assert_eq!((g, m), (field, max)),
            other => panic!("{field}: {other:?}"),
        }
    }
    assert_eq!(b.list(true).unwrap().len(), 1, "refusals wrote nothing");
}

#[test]
fn empty_title_and_control_chars_refused() {
    let b = book("create-empty");
    let mut t = new_ticket();
    t.title = "   ".into();
    assert!(matches!(b.create(&t), Err(Error::Empty { field: "title" })));
    let mut t = new_ticket();
    t.title = "Nocturne\u{0}x".into();
    assert!(matches!(
        b.create(&t),
        Err(Error::Control { field: "title" })
    ));
}

#[test]
fn bad_page_urls_refused() {
    let b = book("create-url");
    for u in [
        "javascript:alert(1)",
        "https://evil.example/",
        "https://nocturne.example.evil.example/",
        "https://nocturne.example@evil.example/",
        "//nocturne.example/x",
        "//evil.example/x",
        "/\\evil.example/x",
        "http://nocturne.example/",
        "https://nocturne.example/ x",
        "data:text/html,hi",
    ] {
        let mut t = new_ticket();
        t.page_url = Some(u.into());
        assert!(matches!(b.create(&t), Err(Error::BadUrl(_))), "{u}");
    }
    for u in ["https://nocturne.example", "https://Nocturne.example/a#b"] {
        let mut t = new_ticket();
        t.page_url = Some(u.into());
        assert!(b.create(&t).is_ok(), "{u}");
    }
}

#[test]
fn own_path_page_url_resolves_against_the_origin() {
    let b = book("create-path");
    for (u, want) in [
        ("/docs/a?x=1#y", "https://nocturne.example/docs/a?x=1#y"),
        ("/", "https://nocturne.example/"),
    ] {
        let mut t = new_ticket();
        t.page_url = Some(u.into());
        assert_eq!(b.create(&t).unwrap().page_url.as_deref(), Some(want), "{u}");
    }
    let mut t = new_ticket();
    t.page_url = Some(format!("/{}", "a".repeat(2048 - 20)));
    assert!(
        matches!(b.create(&t), Err(Error::BadUrl(_))),
        "resolved over the cap"
    );
}

#[test]
fn anonymous_reporter_stores_only_a_hash() {
    let b = book("create-anon");
    let mut t = new_ticket();
    t.reporter = Reporter::anonymous("raw-token-nocturne");
    let got = b.create(&t).unwrap();
    let Reporter::Anon(h) = &got.reporter else {
        panic!()
    };
    assert_eq!(h.len(), 64);
    assert!(!h.contains("raw-token"));
}
