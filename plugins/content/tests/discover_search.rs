//! C6-06 search: FTS operators are literals, drafts/archived never found, additive
//! rebuild keeps the old table, the publish job syncs.

mod common;

use common::disc::site;
use lilith_plugin_content::discover::search::fts_query;
use lilith_plugin_content::Content;
use lilith_sdk::Plugin;

fn ids(s: &common::disc::Site, q: &str) -> Vec<String> {
    s.disc
        .search(q, 50)
        .unwrap()
        .into_iter()
        .map(|h| h.title)
        .collect()
}

#[test]
fn operator_input_is_literal() {
    let s = site();
    s.disc.sync().unwrap();
    assert_eq!(
        fts_query("NEAR(a b) OR *"),
        Some("\"NEAR(a\" \"b)\" \"OR\"".into())
    );
    assert_eq!(
        fts_query("say \"hi\""),
        Some("\"say\" \"\"\"hi\"\"\"".into())
    );
    assert_eq!(fts_query("* \" ( )"), None);
    // "or" is a word in the moth post; as a query it is that word, not an operator.
    assert_eq!(ids(&s, "OR"), ["Moth hour"]);
    assert_eq!(ids(&s, "market OR zebra"), Vec::<String>::new());
    let mut m = ids(&s, "market");
    m.sort();
    assert_eq!(m, ["About", "First light"]);
    for q in [
        "NEAR(market dusk)",
        "mark*",
        "\"",
        "dusk\"",
        "a AND",
        "-x",
        "title:market",
        "{x}",
        "^market",
    ] {
        assert!(s.disc.search(q, 10).is_ok(), "{q}");
    }
    assert!(
        ids(&s, "mark*").is_empty(),
        "prefix operator must not expand"
    );
}

#[test]
fn unpublished_never_found_and_sync_follows_status() {
    let s = site();
    assert_eq!(s.disc.sync().unwrap().indexed, 4);
    for w in [
        "zebra",
        "draftword",
        "scheduledword",
        "archivedword",
        "hiddenword",
    ] {
        assert!(ids(&s, w).is_empty(), "{w}");
    }
    // Archive after indexing: hidden at once (visibility re-check), removed on sync.
    s.tree.archive(&s.first).unwrap();
    assert!(ids(&s, "dusk").is_empty());
    assert_eq!(s.disc.sync().unwrap().removed, 1);
    // Publishing the draft indexes it on the next sync.
    s.tree.publish(&s.draft).unwrap();
    assert_eq!(s.disc.sync().unwrap().indexed, 1);
    assert_eq!(ids(&s, "zebra"), ["Draft secret"]);
    assert_eq!(s.disc.sync().unwrap(), Default::default());
}

#[test]
fn rebuild_is_additive_and_swaps_pointer() {
    let s = site();
    s.disc.sync().unwrap();
    assert_eq!(s.disc.index_version().unwrap(), Some(1));
    assert_eq!(s.disc.rebuild().unwrap(), 2);
    assert_eq!(s.disc.index_version().unwrap(), Some(2));
    let tables: Vec<(String,)> = s.store.read(|c| c.all(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('content_fts_1', 'content_fts_2') ORDER BY name",
        [],
    )).unwrap();
    assert_eq!(
        tables,
        [
            ("content_fts_1".to_string(),),
            ("content_fts_2".to_string(),)
        ]
    );
    let (old,): (i64,) = s
        .store
        .read(|c| c.one("SELECT count(*) FROM content_fts_1", []))
        .unwrap();
    assert_eq!(old, 4, "old table kept with its rows");
    assert_eq!(ids(&s, "dusk"), ["First light"]);
}

#[test]
fn results_are_capped() {
    let s = site();
    for i in 0..30 {
        let id = s.post(
            &s.notes,
            &format!("lantern-{i}"),
            &format!("Lantern {i}"),
            "lantern",
        );
        s.publish(&id);
    }
    s.disc.sync().unwrap();
    assert_eq!(s.disc.search("lantern", 1000).unwrap().len(), 20);
}

#[test]
fn publish_job_syncs_index() {
    let s = site();
    let p = Content::new(s.tree.clone()).with_discover(s.disc.clone());
    let job = p.jobs().into_iter().next().unwrap();
    (job.run)("{}").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(ids(&s, "dusk"), ["First light"]);
}
