//! Soft delete keeps the thread shape: the row and its children stay, the body (and
//! every revision) is scrubbed to the tombstone, and the tombstone renders.

mod common;

use common::{new, rig, say, text, ADA, BO};
use lilith_plugin_community::comments::TOMBSTONE;
use lilith_plugin_community::Error;

#[test]
fn deleted_comment_keeps_children_and_renders_tombstone() {
    let (c, _) = rig("delete_shape");
    c.set_comments("docs", true).unwrap();
    let top = say(&c, "docs", None, "Nocturne secret plan");
    let kid = c
        .post(&new("docs", Some(&top), BO, text("a reply")))
        .unwrap();
    c.edit(&top, ADA, &text("Nocturne secret plan v2")).unwrap();
    c.delete(&top, ADA).unwrap();

    let t = c.thread("docs").unwrap();
    assert_eq!(t.comments.len(), 2);
    let gone = &t.comments[0];
    assert!(gone.deleted && gone.mentions.is_empty());
    assert_eq!(t.children(None)[0].id, top);
    assert_eq!(t.children(Some(&top))[0].id, kid);

    let html = c.render("docs").unwrap();
    assert!(html.contains(TOMBSTONE), "{html}");
    assert!(html.contains("a reply"));
    assert!(!html.contains("secret"), "{html}");
    assert!(html.contains("li-comment--deleted"));
    // Revisions are scrubbed too.
    for r in c.revisions(&top).unwrap() {
        assert!(!r.body.html().contains("secret"));
    }
    // Deleting twice is fine; nothing was removed.
    c.scrub(&top).unwrap();
    assert_eq!(c.thread("docs").unwrap().comments.len(), 2);
}

#[test]
fn only_the_author_deletes_and_deleted_is_frozen() {
    let (c, _) = rig("delete_rules");
    c.set_comments("docs", true).unwrap();
    let top = say(&c, "docs", None, "mine");
    assert!(matches!(c.delete(&top, BO), Err(Error::NotAuthor)));
    assert!(matches!(c.delete(&top, ""), Err(Error::NotAuthor)));
    c.delete(&top, ADA).unwrap();
    assert!(matches!(
        c.edit(&top, ADA, &text("back")),
        Err(Error::Deleted)
    ));
    let r = c.post(&new("docs", Some(&top), BO, text("reply to gone")));
    assert!(matches!(r, Err(Error::Deleted)));
    assert!(matches!(c.delete("nope", ADA), Err(Error::NoComment(_))));
}
