//! Edit window (default 15 min, configurable) with append-only revisions.

mod common;

use common::{rig, say, text, ADA, BO};
use lilith_plugin_community::comments::DEFAULT_EDIT_MS;
use lilith_plugin_community::Error;

#[test]
fn edit_within_window_keeps_prior_revision() {
    let (c, clock) = rig("edit_window");
    c.set_comments("docs", true).unwrap();
    let id = say(&c, "docs", None, "first draft");
    clock.advance(60_000);
    c.edit(&id, ADA, &text("second draft")).unwrap();
    c.edit(&id, ADA, &text("third draft")).unwrap();

    let revs = c.revisions(&id).unwrap();
    assert_eq!(revs.len(), 2);
    assert_eq!((revs[0].rev, revs[1].rev), (1, 2));
    assert!(revs[0].body.html().contains("first draft"));
    assert!(revs[1].body.html().contains("second draft"));
    let t = c.thread("docs").unwrap();
    assert!(t.comments[0].body.html().contains("third draft"));
    assert!(t.comments[0].edited_at.is_some());
}

#[test]
fn edit_after_window_is_refused() {
    let (c, clock) = rig("edit_closed");
    c.set_comments("docs", true).unwrap();
    let id = say(&c, "docs", None, "Nocturne launch notes");
    clock.advance(DEFAULT_EDIT_MS + 1);
    assert!(matches!(
        c.edit(&id, ADA, &text("late")),
        Err(Error::EditClosed)
    ));
    assert!(c.revisions(&id).unwrap().is_empty());
    let t = c.thread("docs").unwrap();
    assert!(t.comments[0].body.html().contains("launch notes"));
}

#[test]
fn window_is_configurable_and_author_only() {
    let (c, clock) = rig("edit_config");
    c.set_comments("docs", true).unwrap();
    c.set_edit_window_ms(1_000).unwrap();
    let id = say(&c, "docs", None, "quick");
    assert!(matches!(
        c.edit(&id, BO, &text("hijack")),
        Err(Error::NotAuthor)
    ));
    assert!(matches!(
        c.edit(&id, "stranger", &text("x")),
        Err(Error::NotMember)
    ));
    clock.advance(1_001);
    assert!(matches!(
        c.edit(&id, ADA, &text("too late")),
        Err(Error::EditClosed)
    ));
    assert!(c.set_edit_window_ms(-1).is_err());
    c.set_edit_window_ms(0).unwrap();
    let id2 = say(&c, "docs", None, "frozen");
    clock.advance(1);
    assert!(matches!(
        c.edit(&id2, ADA, &text("no")),
        Err(Error::EditClosed)
    ));
}
