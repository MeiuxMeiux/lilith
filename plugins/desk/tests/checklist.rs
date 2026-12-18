//! W4-09 publish checklist: each blocking item fails on its own; affiliate links,
//! emails and phone numbers are caught; a heavy Momus verdict blocks machine drafts
//! and only advises on human ones.
mod common;

use common::*;
use lilith_plugin_desk::checklist::{blocking, run};
use lilith_plugin_desk::{text, Action, Edit, Error, Kind, Origin, State, Story};
use serde_json::{json, Value};

fn story(origin: Origin, body: Value) -> Story {
    Story {
        id: "s1".into(),
        kind: Kind::News,
        origin,
        state: State::Pending,
        headline: "Nocturne ships".into(),
        byline: "Nocturne Desk".into(),
        splash: "media/splash.webp".into(),
        body,
        author: WRITER.into(),
        node_id: None,
        created_at: T0,
        updated_at: T0,
    }
}

fn failed(s: &Story) -> Vec<&'static str> {
    blocking(&run(s)).iter().map(|c| c.id).collect()
}

fn with(extra: Value) -> Value {
    let mut b = common::words(320);
    b.push(extra);
    Value::Array(b)
}

#[test]
fn a_good_story_passes_and_each_item_fails_alone() {
    let ok = story(Origin::Human, good_body());
    assert!(failed(&ok).is_empty(), "{:?}", run(&ok));
    let mut s = ok.clone();
    s.headline = " ".into();
    assert_eq!(failed(&s), ["headline"]);
    let mut s = ok.clone();
    s.body = Value::Array(common::words(299));
    assert_eq!(failed(&s), ["words"]);
    let mut s = ok.clone();
    s.splash.clear();
    assert_eq!(failed(&s), ["splash"]);
    let mut s = ok.clone();
    s.byline.clear();
    assert_eq!(failed(&s), ["byline"]);
}

#[test]
fn affiliate_email_and_phone_block() {
    let link = |href: &str| json!({ "kind": "rich_text", "spans": [{ "text": "shop", "marks": [{ "link": { "href": href } }] }] });
    let s = story(
        Origin::Human,
        with(link("https://shop.example/item?tag=nocturne-20")),
    );
    assert_eq!(failed(&s), ["affiliate"]);
    let s = story(
        Origin::Human,
        with(json!({ "kind": "cta", "label": "Buy", "href": "https://amzn.to/x" })),
    );
    assert_eq!(failed(&s), ["affiliate"]);
    let s = story(
        Origin::Human,
        with(link("https://example.com/item?tagged=1&page=2")),
    );
    assert!(failed(&s).is_empty(), "tagged is not tag");
    let p = |t: &str| json!({ "kind": "rich_text", "spans": [{ "text": t }] });
    let s = story(
        Origin::Human,
        with(p("Write to desk@nocturne.example today.")),
    );
    assert_eq!(failed(&s), ["email"]);
    let s = story(Origin::Human, with(p("Call (555) 010-0199 after nine.")));
    assert_eq!(failed(&s), ["phone"]);
    let s = story(Origin::Human, with(p("Ring +44 20 7946 0000 now.")));
    assert_eq!(failed(&s), ["phone"]);
    let s = story(
        Origin::Human,
        with(p("Released in 2024, used by 1,500 teams; v2.1.3.")),
    );
    assert!(failed(&s).is_empty(), "{:?}", run(&s));
    assert!(text::affiliate("HTTPS://X.EXAMPLE/?REF=abc"));
    assert!(!text::has_email("@nocturne on the feed"));
}

#[test]
fn momus_blocks_machine_and_advises_human() {
    let leak = json!({ "kind": "rich_text", "spans": [{ "text": "As an AI, I cannot review the Nocturne roadmap." }] });
    let human = story(Origin::Human, with(leak.clone()));
    let m = run(&human).into_iter().find(|c| c.id == "momus").unwrap();
    assert!(!m.ok && !m.blocking, "advises: {m:?}");
    assert!(failed(&human).is_empty());
    let machine = story(Origin::Machine, with(leak.clone()));
    assert_eq!(failed(&machine), ["momus"]);

    // Through the desk: a machine draft with the leak cannot publish; nothing is written.
    let r = rig("check_machine");
    let d = r
        .desk
        .machine_draft(BOT, "Nocturne 2.1", &with(leak))
        .unwrap();
    let e = Edit {
        byline: Some("Nocturne Desk".into()),
        splash: Some("media/s.webp".into()),
        ..Edit::default()
    };
    r.desk.edit(ED, &d.id, &e).unwrap();
    r.desk.act(BOT, &d.id, Action::Submit, "").unwrap();
    let err = r.desk.act(OWNER, &d.id, Action::Publish, "").unwrap_err();
    match &err {
        Error::Checklist(c) => assert_eq!(c.iter().map(|c| c.id).collect::<Vec<_>>(), ["momus"]),
        e => panic!("{e}"),
    }
    assert_eq!(err.status(), 422);
    assert_eq!(r.count("content_nodes"), 0, "no content written");
    assert_eq!(r.desk.checklist(ED, &d.id).unwrap().len(), 8);
}
