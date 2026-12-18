//! Portable fixture: the Nocturne site as a hand-written import folder (fixed ids), an
//! install helper over one in-memory store, and folder/row snapshots for comparisons.

use std::path::Path;
use std::sync::atomic::AtomicI64;
use std::sync::Arc;

use lilith_plugin_content::{Portable, RenderCfg, Revisions, Tree};
use lilith_store::Store;
use serde_json::{json, Value};

use super::{store, Manual};

pub const EMBED_HOST: &str = "video.nocturne.test";

pub struct Install {
    pub store: Store,
    pub tree: Tree,
    pub revs: Revisions,
    pub port: Portable,
}

/// An empty install (in-memory store, clock at 5000 ms).
pub fn install() -> Install {
    let store = store();
    let clock = Manual(Arc::new(AtomicI64::new(5_000)));
    let clk: lilith_plugin_content::Clock = Arc::new(move || clock.now());
    let cfg = RenderCfg {
        embed_hosts: vec![EMBED_HOST.into()],
        ..Default::default()
    };
    Install {
        tree: Tree::new(store.clone(), clk.clone()),
        revs: Revisions::new(store.clone(), clk.clone()),
        port: Portable::new(store.clone(), clk, cfg),
        store,
    }
}

/// One node document as an agent would write it.
#[allow(clippy::too_many_arguments)]
pub fn doc(
    id: &str,
    kind: &str,
    parent: &str,
    slug: &str,
    status: &str,
    order: i64,
    body: Value,
) -> Value {
    json!({"id": id, "kind": kind, "slug": slug, "parent": parent, "title": slug.to_uppercase(),
           "status": status, "order": order, "body": body})
}

/// Write `v` as `<dir>/<path>.json`, creating folders.
pub fn put(dir: &Path, path: &str, v: &Value) {
    let p = dir.join(format!("{path}.json"));
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, serde_json::to_vec_pretty(v).unwrap()).unwrap();
}

/// The Nocturne fixture folder.
pub fn nocturne(dir: &Path) {
    let mut journal = doc(
        "01NOCJOURNAL",
        "area",
        "",
        "journal",
        "published",
        0,
        json!([]),
    );
    journal["settings"] = json!({"theme": "dusk", "comments.on": "1"});
    journal["published_at"] = json!(1_000);
    put(dir, "journal", &journal);
    let moon = json!([
        {"kind": "heading", "level": 1, "text": "Moon notes"},
        {"kind": "rich_text", "spans": [{"text": "Waxing "}, {"text": "gibbous", "marks": ["bold"]}]},
        {"kind": "image", "src": "media/moon.webp", "alt": "The moon"},
        {"kind": "embed", "url": "https://video.nocturne.test/v/night_01", "title": "Night"}
    ]);
    put(
        dir,
        "journal/moon-notes",
        &doc(
            "01NOCMOON",
            "post",
            "journal",
            "moon-notes",
            "published",
            0,
            moon,
        ),
    );
    let mut first = doc(
        "01NOCFIRST",
        "post",
        "journal",
        "first-light",
        "scheduled",
        1,
        json!([]),
    );
    first["publish_at"] = json!(9_000);
    put(dir, "journal/first-light", &first);
    let about = json!([
        {"kind": "columns", "columns": [[{"kind": "quote", "text": "Quiet hours."}],
                                        [{"kind": "list", "items": ["dusk", "dawn"]}]]},
        {"kind": "gallery", "images": [{"src": "media/a.webp"}, {"src": "media/b.webp", "alt": "B"}]}
    ]);
    put(
        dir,
        "about",
        &doc("01NOCABOUT", "page", "", "about", "draft", 1, about),
    );
    put(
        dir,
        "about/team",
        &doc(
            "01NOCTEAM",
            "section",
            "about",
            "team",
            "archived",
            0,
            json!([]),
        ),
    );
}
