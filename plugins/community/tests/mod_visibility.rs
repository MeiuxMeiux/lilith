//! Moderation visibility: held (hold rules) and shadow comments reach only their
//! author and moderators; hidden comments keep their place with the body withheld.

mod common;

use common::moderation::{modrig, MO, NEWBIE};
use common::{new, text, ADA, BO};
use lilith_plugin_community::{Error, HoldRules};
use serde_json::json;

fn ids(r: &common::moderation::ModRig, viewer: Option<&str>) -> Vec<String> {
    let t = r.c.thread_for("docs", viewer).unwrap();
    t.comments.into_iter().map(|c| c.id).collect()
}

#[test]
fn held_comment_reaches_only_author_and_moderator() {
    let r = modrig("mod_held");
    r.c.set_comments("docs", true).unwrap();
    let held =
        r.c.post(&new("docs", None, NEWBIE, text("hello Nocturne")))
            .unwrap();
    let reply =
        r.c.post(&new("docs", Some(&held), MO, text("welcome")))
            .unwrap();
    for v in [None, Some(ADA), Some(BO)] {
        assert!(ids(&r, v).is_empty(), "{v:?} saw a held comment");
    }
    assert!(!r.c.render("docs").unwrap().contains("hello Nocturne"));
    let mine = r.c.thread_for("docs", Some(NEWBIE)).unwrap();
    assert!(mine.comments[0].held);
    assert_eq!(ids(&r, Some(MO)), vec![held.clone(), reply.clone()]);
    assert!(r
        .c
        .render_for("docs", Some(MO))
        .unwrap()
        .contains("li-comment--held"));

    r.c.approve(MO, &held, "looks fine").unwrap();
    assert_eq!(ids(&r, None), vec![held, reply]);
    assert_eq!(r.audit_rows(), 1);
}

#[test]
fn link_and_mention_rules_hold_and_are_configurable() {
    let r = modrig("mod_rules");
    r.c.set_comments("docs", true).unwrap();
    let link = json!([{ "text": "see https://nocturne.example" }]);
    let a = r.c.post(&new("docs", None, ADA, link.clone())).unwrap();
    let marked = json!([{ "text": "docs", "marks": [{ "link": { "href": "/docs" } }] }]);
    let b = r.c.post(&new("docs", None, ADA, marked)).unwrap();
    let mo = r.c.post(&new("docs", None, MO, link.clone())).unwrap();
    assert_eq!(ids(&r, Some(BO)), vec![mo], "moderators are exempt");
    assert_eq!(ids(&r, Some(ADA)).len(), 3);
    let _ = (a, b);

    let rules = HoldRules {
        new_days: 0,
        links: false,
        max_mentions: 1,
    };
    r.c.set_hold_rules(rules).unwrap();
    assert_eq!(r.c.hold_rules().unwrap(), rules);
    r.c.post(&new("docs", None, NEWBIE, link)).unwrap();
    r.c.post(&new("docs", None, ADA, text("hi @ada and @bo")))
        .unwrap();
    assert_eq!(
        ids(&r, Some(BO)).len(),
        2,
        "newbie+link pass, two mentions held"
    );
}

#[test]
fn hidden_keeps_place_and_withholds_body() {
    let r = modrig("mod_hide");
    r.c.set_comments("docs", true).unwrap();
    let top =
        r.c.post(&new("docs", None, ADA, text("rude words")))
            .unwrap();
    let kid =
        r.c.post(&new("docs", Some(&top), BO, text("reply stays")))
            .unwrap();
    r.c.hide(MO, &top, "abuse").unwrap();
    let anon = r.c.thread("docs").unwrap();
    assert_eq!(anon.comments.len(), 2);
    assert!(anon.comments[0].hidden);
    assert!(!r.c.render("docs").unwrap().contains("rude words"));
    assert!(r.c.render("docs").unwrap().contains("reply stays"));
    let author = r.c.render_for("docs", Some(ADA)).unwrap();
    assert!(!author.contains("rude words"));
    assert!(r
        .c
        .render_for("docs", Some(MO))
        .unwrap()
        .contains("rude words"));
    r.c.approve(MO, &top, "appeal upheld").unwrap();
    assert!(r.c.render("docs").unwrap().contains("rude words"));
    assert_eq!(ids(&r, None), vec![top, kid]);
}

#[test]
fn shadow_limit_hides_from_others_and_slows_posting() {
    let r = modrig("mod_shadow");
    r.c.set_comments("docs", true).unwrap();
    r.c.shadow_limit(MO, BO, "spam wave", None).unwrap();
    let s = r.c.post(&new("docs", None, BO, text("buy now"))).unwrap();
    assert_eq!(ids(&r, Some(BO)), vec![s.clone()]);
    assert!(!r.c.thread_for("docs", Some(BO)).unwrap().comments[0].held);
    assert!(ids(&r, Some(ADA)).is_empty() && ids(&r, None).is_empty());
    assert_eq!(ids(&r, Some(MO)), vec![s.clone()]);
    let again = r.c.post(&new("docs", None, BO, text("again")));
    assert!(matches!(again, Err(Error::RateLimited)));
    r.clock.advance(600_000);
    r.c.post(&new("docs", None, BO, text("later"))).unwrap();

    r.c.unshadow(MO, BO, "calmed down").unwrap();
    let open =
        r.c.post(&new("docs", None, BO, text("visible now")))
            .unwrap();
    assert_eq!(ids(&r, Some(ADA)), vec![open]);
    assert_eq!(r.audit_rows(), 2);
    assert!(r.audit_ok());
}
