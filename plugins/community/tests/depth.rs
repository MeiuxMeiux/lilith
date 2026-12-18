//! Depth limit: default 5, configurable; a reply past the limit attaches to the
//! ancestor at limit - 1 so it lands at the deepest level.

mod common;

use common::{rig, say};
use lilith_plugin_community::comments::DEFAULT_DEPTH;

fn depth_of(c: &lilith_plugin_community::Comments, id: &str) -> (i64, Option<String>) {
    let t = c.thread("docs").unwrap();
    let x = t.comments.iter().find(|x| x.id == id).unwrap();
    (x.depth, x.parent.clone())
}

#[test]
fn default_limit_is_five_and_deeper_replies_flatten() {
    let (c, _) = rig("depth_default");
    c.set_comments("docs", true).unwrap();
    assert_eq!(c.depth_limit().unwrap(), DEFAULT_DEPTH);
    let mut ids = vec![say(&c, "docs", None, "level 1")];
    for i in 2..=5 {
        let p = ids.last().cloned();
        ids.push(say(&c, "docs", p.as_deref(), &format!("level {i}")));
    }
    assert_eq!(depth_of(&c, &ids[4]).0, 5);
    // Replying to the depth-5 comment attaches to its depth-4 parent.
    let deep = say(&c, "docs", Some(&ids[4]), "too deep");
    assert_eq!(depth_of(&c, &deep), (5, Some(ids[3].clone())));
    // And again from the flattened reply.
    let deeper = say(&c, "docs", Some(&deep), "still too deep");
    assert_eq!(depth_of(&c, &deeper), (5, Some(ids[3].clone())));
}

#[test]
fn limit_is_configurable_and_bounded() {
    let (c, _) = rig("depth_config");
    c.set_comments("docs", true).unwrap();
    c.set_depth_limit(2).unwrap();
    assert_eq!(c.depth_limit().unwrap(), 2);
    let a = say(&c, "docs", None, "top");
    let b = say(&c, "docs", Some(&a), "reply");
    let d = say(&c, "docs", Some(&b), "reply to reply");
    assert_eq!(depth_of(&c, &b), (2, Some(a.clone())));
    assert_eq!(depth_of(&c, &d), (2, Some(a.clone())));
    assert!(c.set_depth_limit(0).is_err());
    assert!(c.set_depth_limit(33).is_err());
    assert_eq!(c.depth_limit().unwrap(), 2);
}

#[test]
fn limit_one_is_flat_and_lowering_keeps_old_rows() {
    let (c, _) = rig("depth_one");
    c.set_comments("docs", true).unwrap();
    let a = say(&c, "docs", None, "top");
    let b = say(&c, "docs", Some(&a), "reply");
    let d = say(&c, "docs", Some(&b), "deeper");
    c.set_depth_limit(1).unwrap();
    let e = say(&c, "docs", Some(&d), "flat now");
    assert_eq!(depth_of(&c, &e), (1, None));
    // Lowering the limit moves nothing already posted.
    assert_eq!(depth_of(&c, &d), (3, Some(b.clone())));
}

#[test]
fn parent_must_be_on_the_same_node() {
    let (c, _) = rig("depth_node");
    c.set_comments("nocturne", true).unwrap();
    let a = say(&c, "docs", None, "on docs");
    let r = c.post(&common::new(
        "blog",
        Some(&a),
        common::ADA,
        common::text("x"),
    ));
    assert!(r.is_err());
}
