//! Shared W7-02 fixture: lantern posts across two communities, and the entity.

use super::{pace, rig, Mem, Rig, T0};
use lilith_plugin_dantalion::{Entities, Kind, RawItem};

pub fn item(n: i64, community: &str, body: &str) -> RawItem {
    RawItem {
        id: format!("p{n}"),
        kind: Kind::Post,
        community: community.into(),
        thread: None,
        parent: None,
        author: Some("LanternKeeper".into()),
        title: String::new(),
        body: body.into(),
        score: 1,
        created: T0 + n * 86_400,
    }
}

/// 3 good + 1 bad lantern posts in nocturne, 1 good in vesper.
pub fn seeded() -> (Rig, Entities) {
    let r = rig();
    let items = vec![
        item(1, "nocturne", "the lantern is great"),
        item(2, "nocturne", "love this lantern, works"),
        item(3, "nocturne", "best lantern ever"),
        item(4, "nocturne", "lantern broken, avoid"),
        item(5, "vesper", "great lantern"),
        item(6, "vesper", "moths only"),
    ];
    let src = Mem::new("import", items);
    for c in ["nocturne", "vesper"] {
        r.watches().add(c, T0 - 10, "import", "").unwrap();
    }
    r.worker(pace(), src).run(50).unwrap();
    let es = Entities(r.archive.clone());
    es.put("lantern", "lantern").unwrap();
    (r, es)
}
