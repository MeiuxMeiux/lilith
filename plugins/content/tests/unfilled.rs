//! DS-56: a page still holding a `{{fill:<field>}}` placeholder never goes public, so it
//! cannot leave the curtain. The fixture import keeps it a draft; publish and schedule
//! refuse it (title, setting or newest revision); the publish job skips it; once the
//! placeholder is gone the page publishes as usual.

mod common;

use std::sync::Arc;

use lilith_plugin_content::portable::fixture;
use lilith_plugin_content::{Error, Kind, Revisions, Status, Tree};
use serde_json::json;

fn rig() -> (Tree, Revisions, String) {
    let store = common::store();
    let clk: lilith_plugin_content::Clock = Arc::new(|| 5_000);
    let tree = Tree::new(store.clone(), clk.clone());
    let node = tree.create(None, Kind::Page, "about", "About").unwrap().id;
    (tree, Revisions::new(store, clk), node)
}

fn text(t: &str) -> Vec<serde_json::Value> {
    vec![json!({"kind": "rich_text", "spans": [{"text": t}]})]
}

#[test]
fn fixture_page_with_a_marker_imports_as_draft() {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir(t.path().join("pages")).unwrap();
    let page = |slug: &str, body: &str| {
        format!("slug = \"{slug}\"\ntitle = \"T\"\n[[blocks]]\nkind = \"text\"\nheading = \"H\"\nbody = \"{body}\"\n")
    };
    let pages = t.path().join("pages");
    std::fs::write(pages.join("about.toml"), page("about", "{{fill:bio}}")).unwrap();
    std::fs::write(pages.join("home.toml"), page("home", "Hello")).unwrap();
    let docs = fixture::docs(t.path()).unwrap();
    let about = docs.iter().find(|d| d.slug == "about").unwrap();
    let home = docs.iter().find(|d| d.slug == "home").unwrap();
    assert_eq!((about.status.as_str(), about.published_at), ("draft", None));
    assert_eq!(home.status, "published");
}

#[test]
fn publish_and_schedule_refuse_a_marker_until_it_is_filled() {
    let (tree, revs, id) = rig();
    revs.save(&id, &text("{{fill:bio}}"), "owner").unwrap();
    assert!(matches!(tree.publish(&id), Err(Error::Unfilled(_))));
    assert!(matches!(tree.schedule(&id, 9_000), Err(Error::Unfilled(_))));
    assert_eq!(tree.get(&id).unwrap().status, Status::Draft);
    revs.save(&id, &text("Plays long sets."), "owner").unwrap();
    tree.set_setting(&id, "summary", "{{fill:tagline}}")
        .unwrap();
    assert!(matches!(tree.publish(&id), Err(Error::Unfilled(_))));
    tree.set_setting(&id, "summary", "About Nocturne.").unwrap();
    assert_eq!(tree.publish(&id).unwrap().status, Status::Published);
}

#[test]
fn the_publish_job_skips_a_page_that_gained_a_marker() {
    let (tree, revs, id) = rig();
    revs.save(&id, &text("Ready."), "owner").unwrap();
    tree.schedule(&id, 1_000).unwrap();
    revs.save(&id, &text("{{fill:bio}}"), "owner").unwrap();
    assert!(tree.publish_due().unwrap().is_empty());
    assert_eq!(tree.get(&id).unwrap().status, Status::Scheduled);
    let other = tree.create(None, Kind::Page, "home", "Home").unwrap().id;
    tree.schedule(&other, 1_000).unwrap();
    assert_eq!(tree.publish_due().unwrap(), vec![other]);
}
