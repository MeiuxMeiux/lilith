//! Per-node on/off with nearest-ancestor inheritance and explicit child override.

mod common;

use common::{new, rig, say, text, ADA};
use lilith_plugin_community::Error;

#[test]
fn off_at_parent_hides_children_unless_child_overrides_on() {
    let (c, _) = rig("switch_inherit");
    // Opt-in: nothing set anywhere = off.
    assert!(!c.comments_on("setup").unwrap());
    c.set_comments("nocturne", true).unwrap();
    let s = say(&c, "setup", None, "on via root");
    assert!(c.comments_on("guides").unwrap());

    c.set_comments("docs", false).unwrap();
    for n in ["docs", "guides", "setup"] {
        assert!(!c.comments_on(n).unwrap(), "{n}");
        assert!(matches!(c.thread(n), Err(Error::Off)));
    }
    assert!(c.comments_on("blog").unwrap());
    let r = c.post(&new("setup", None, ADA, text("refused")));
    assert!(matches!(r, Err(Error::Off)));

    // Child override wins over the off parent, for its own subtree.
    c.set_comments("guides", true).unwrap();
    assert!(!c.comments_on("docs").unwrap());
    assert!(c.comments_on("setup").unwrap());
    let t = c.thread("setup").unwrap();
    assert_eq!(t.comments[0].id, s, "comments survive being switched off");

    // Clearing the override inherits the parent's off again.
    c.inherit_comments("guides").unwrap();
    assert!(!c.comments_on("setup").unwrap());
}

#[test]
fn unknown_nodes_are_refused() {
    let (c, _) = rig("switch_unknown");
    assert!(matches!(c.comments_on("ghost"), Err(Error::NoNode(_))));
    assert!(matches!(
        c.set_comments("ghost", true),
        Err(Error::NoNode(_))
    ));
    let r = c.post(&new("ghost", None, ADA, text("x")));
    assert!(matches!(r, Err(Error::NoNode(_))));
}
