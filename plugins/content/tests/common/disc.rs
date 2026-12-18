//! Discover fixture: the Nocturne site with every status, plus hostile text helpers.

use std::sync::atomic::AtomicI64;
use std::sync::Arc;

use lilith_plugin_content::discover::{Base, Cfg};
use lilith_plugin_content::{Discover, Kind, Revisions, Tree};
use serde_json::{json, Value};

use super::{store, Manual};

pub const T0: i64 = 1_795_060_380_000;

pub struct Site {
    pub store: lilith_store::Store,
    pub tree: Tree,
    pub revs: Revisions,
    pub disc: Discover,
    pub clock: Manual,
    pub notes: String,
    pub draft: String,
    pub gone: String,
    pub first: String,
}

pub fn text(s: &str) -> Vec<Value> {
    vec![json!({"kind": "rich_text", "spans": [{"text": s}]})]
}

impl Site {
    pub fn post(&self, parent: &str, slug: &str, title: &str, body: &str) -> String {
        self.clock.advance(60_000);
        let n = self
            .tree
            .create(Some(parent), Kind::Post, slug, title)
            .unwrap();
        self.revs
            .save(&n.id, &text(body), "nocturne-editor")
            .unwrap();
        n.id
    }
    pub fn publish(&self, id: &str) {
        self.clock.advance(60_000);
        self.tree.publish(id).unwrap();
    }
}

/// Notes area (published) with published, draft, scheduled and archived posts; a
/// draft Lab area holding a published post; a published About page.
pub fn site() -> Site {
    let clock = Manual(Arc::new(AtomicI64::new(T0)));
    let c = clock.clone();
    let st = store();
    let now: lilith_plugin_content::Clock = Arc::new(move || c.now());
    let cfg = Cfg::new(Base::parse("https://nocturne.test").unwrap(), "Nocturne");
    let tree = Tree::new(st.clone(), now.clone());
    let revs = Revisions::new(st.clone(), now.clone());
    let disc = Discover::new(st.clone(), now, cfg);
    let notes = tree.create(None, Kind::Area, "notes", "Notes").unwrap().id;
    let mut s = Site {
        store: st,
        tree,
        revs,
        disc,
        clock,
        notes: notes.clone(),
        draft: String::new(),
        gone: String::new(),
        first: String::new(),
    };
    s.publish(&notes);
    s.first = s.post(
        &notes,
        "first-light",
        "First light",
        "The night market opens at dusk.",
    );
    s.publish(&s.first.clone());
    let moth = s.post(
        &notes,
        "moth-hour",
        "Moth hour",
        "Moths gather or scatter near lanterns.",
    );
    s.tree
        .set_setting(&moth, "summary", "Lanterns and moths.")
        .unwrap();
    s.publish(&moth);
    s.draft = s.post(&notes, "draft-secret", "Draft secret", "zebra draftword");
    let later = s.post(&notes, "later", "Later", "scheduledword");
    s.tree.schedule(&later, T0 + 86_400_000 * 30).unwrap();
    s.gone = s.post(&notes, "gone", "Gone", "archivedword");
    s.publish(&s.gone.clone());
    s.tree.archive(&s.gone).unwrap();
    let lab = s.tree.create(None, Kind::Area, "lab", "Lab").unwrap().id;
    let hidden = s.post(&lab, "hidden", "Hidden", "hiddenword");
    s.publish(&hidden);
    s.clock.advance(60_000);
    let about = s
        .tree
        .create(None, Kind::Page, "about", "About")
        .unwrap()
        .id;
    s.revs
        .save(
            &about,
            &text("About the Nocturne night market."),
            "nocturne-editor",
        )
        .unwrap();
    s.publish(&about);
    s
}

/// Words that must never appear in public output.
pub const SECRETS: &[&str] = &[
    "Draft secret",
    "draftword",
    "scheduledword",
    "Later",
    "Gone",
    "archivedword",
    "Hidden",
    "hiddenword",
    "/lab",
];
