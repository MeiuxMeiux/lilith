//! W7-01 acceptance: the second source adapter (a dump file) works offline. NDJSON and
//! `{"data": [...]}` dumps, bad lines skipped and counted, authors stored hashed only.

mod common;

use std::path::Path;
use std::sync::Arc;

use common::{pace, rig};
use lilith_plugin_dantalion::{author_hash, FileSource, Kind, PageReq, Source};

const T: i64 = 1_790_000_000;

fn fixture(name: &str) -> FileSource {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    FileSource::open("import", &p).unwrap()
}

#[test]
fn an_ndjson_dump_backfills_offline_in_pages() {
    let r = rig();
    let src = fixture("nocturne-dump.ndjson");
    assert_eq!(src.skipped(), 1, "the one broken line");
    r.watches().add("nocturne", T, "import", "dump").unwrap();
    let steps = r.worker(pace(), Arc::new(src)).run(100).unwrap();
    assert!(
        steps.len() >= 6,
        "12 posts + 8 comments in pages of 4: {steps:?}"
    );
    assert_eq!(r.archive.count(Some("nocturne")).unwrap(), 20);
    let c = r.archive.item("nc3").unwrap().unwrap();
    assert_eq!(
        (c.kind.as_str(), c.thread_id.as_deref()),
        ("comment", Some("np2"))
    );
    assert_eq!(c.created_at, T + 3 * 60 + 30, "string times parse");
    let p = r.archive.item("np7").unwrap().unwrap();
    assert_eq!(p.author_hash, None, "a deleted account has no hash");
}

#[test]
fn author_names_never_reach_the_store() {
    let r = rig();
    r.watches().add("nocturne", T, "import", "").unwrap();
    let w = r.worker(pace(), Arc::new(fixture("nocturne-dump.ndjson")));
    w.run(100).unwrap();
    let q = "SELECT count(*) FROM dantalion_items WHERE author_hash LIKE '%Keeper%'
        OR body LIKE '%NocturneKeeper%' OR title LIKE '%NocturneKeeper%'";
    let (n,) = r.store.read(|c| c.one::<(i64,)>(q, ())).unwrap();
    assert_eq!(n, 0);
    let p = r.archive.item("np1").unwrap().unwrap();
    assert_eq!(
        p.author_hash,
        author_hash(Some("nocturnekeeper1")),
        "case-folded"
    );
    assert_eq!(p.author_hash.as_ref().map(String::len), Some(64));
}

#[test]
fn a_data_array_dump_filters_by_community_kind_and_window() {
    let src = fixture("moths-dump.json");
    let req = |kind, before| PageReq {
        community: "MOTHS",
        kind,
        before,
        after: T,
        limit: 10,
    };
    let all = src.page(&req(Kind::Post, None)).unwrap();
    assert_eq!(
        all.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        ["mp3", "mp2", "mp1"]
    );
    assert!(src.page(&req(Kind::Comment, None)).unwrap().is_empty());
    assert_eq!(src.page(&req(Kind::Post, Some(T + 120))).unwrap().len(), 1);
    let other = PageReq {
        community: "nocturne",
        ..req(Kind::Post, None)
    };
    assert!(src.page(&other).unwrap().is_empty(), "community field wins");
}

#[test]
fn a_missing_file_fails_at_open_without_a_path_echo() {
    let e = FileSource::open("import", Path::new("/nonexistent/nocturne.json")).unwrap_err();
    assert_eq!(e, "read dump: entity not found");
}
