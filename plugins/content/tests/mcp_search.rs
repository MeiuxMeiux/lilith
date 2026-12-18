//! W7-04d: an MCP publish does not touch the search index or the IndexNow observer
//! (Ctx has neither); the next `Discover::sync` (run by the publish job) diffs stamps
//! (node updated_at + latest rev) and catches up.

mod mcp_rig;

use lilith_mcp::Scope;
use lilith_plugin_content::discover::{Base, Cfg};
use lilith_plugin_content::Discover;
use mcp_rig::ask::call;
use mcp_rig::content_clock;
use serde_json::json;

#[test]
fn search_index_catches_up_after_an_mcp_publish() {
    let r = mcp_rig::rig();
    let id = r.page("about").id;
    let cfg = Cfg::new(Base::parse("https://nocturne.test").unwrap(), "Nocturne");
    let disc = Discover::new(r.store.clone(), content_clock(), cfg);
    disc.sync().unwrap();
    let s = r.server(&[Scope::ContentEdit, Scope::ContentPublish]);
    call(
        &s,
        "pages.save_blocks",
        json!({"id": id, "base_rev": 0, "blocks": [{"kind": "heading", "level": 2, "text": "Moonmoth lantern"}]}),
    );
    call(&s, "pages.set_status", json!({"id": id, "to": "published"}));
    // MCP publish does not touch the index; the next sync (publish job) diffs stamps.
    assert!(disc.search("moonmoth", 10).unwrap().is_empty());
    disc.sync().unwrap();
    let hits = disc.search("moonmoth", 10).unwrap();
    assert_eq!(
        hits.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(),
        [id.as_str()]
    );
}
