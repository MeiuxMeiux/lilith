//! W4-03f: per-query catch-up is bounded by CATCH_UP_MAX and converges; a writer racing
//! the catch-up (temp file DB, threads) loses nothing.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::{rig_on, store, ADA};
use lilith_plugin_community::search::{CommentSearch, CATCH_UP_MAX};
use lilith_search::{Expr, Searchable};
use lilith_store::{params, Store};

/// Insert `n` comments `prefix-<i>` with the word `word` in one transaction.
fn bulk(st: &Store, prefix: &str, word: &str, n: usize) {
    let body = format!(r#"[{{"text":"{word} glow"}}]"#);
    let ins = "INSERT INTO community_comments (id, node_id, depth, author_id, body, created_at)
               VALUES (?1, 'docs', 1, ?2, ?3, ?4)";
    st.write(|k| {
        for i in 0..n {
            k.execute(ins, params![format!("{prefix}-{i:05}"), ADA, body, 10])?;
        }
        Ok(())
    })
    .unwrap();
}

fn count(st: &Store, word: &str) -> i64 {
    let t = "SELECT COUNT(*) FROM community_fts_1 WHERE community_fts_1 MATCH ?1";
    st.read(|k| k.one::<(i64,)>(t, [word])).unwrap().0
}

#[test]
fn two_thousand_pending_converge_in_bounded_steps() {
    let st = store("search_bounded");
    let (c, _) = rig_on(st.clone(), &[ADA]);
    let s = CommentSearch(c);
    assert_eq!(s.catch_up().unwrap(), 0, "log made, nothing pending");
    bulk(&st, "bulk", "moth", 2_000);
    assert_eq!(s.pending().unwrap(), 2_000);

    let e = Expr::parse("moth").unwrap();
    let first = s.query(&e, 50).unwrap();
    let cap = usize::try_from(CATCH_UP_MAX).unwrap();
    assert_eq!(count(&st, "moth"), CATCH_UP_MAX, "first query indexes <= N");
    assert_eq!(first.len(), 50.min(cap));
    assert_eq!(s.pending().unwrap(), 2_000 - CATCH_UP_MAX);

    let mut steps = 1;
    while s.pending().unwrap() > 0 {
        s.query(&e, 50).unwrap();
        steps += 1;
        assert!(steps <= 2_000 / cap + 1, "converges");
    }
    assert_eq!(count(&st, "moth"), 2_000);
}

#[test]
fn concurrent_writer_during_catch_up_loses_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let st = Store::open(dir.path().join("nocturne.sqlite3")).unwrap();
    let mem = store("search_race_schema");
    let schema = "SELECT sql FROM sqlite_master WHERE type IN ('table', 'index')
                  AND name LIKE 'community_%' AND sql IS NOT NULL";
    let ddl: Vec<(String,)> = mem.read(|k| k.all(schema, [])).unwrap();
    st.write(|k| ddl.iter().try_for_each(|(d,)| k.execute(d, []).map(drop)))
        .unwrap();
    let (c, _) = rig_on(st.clone(), &[ADA]);
    let s = CommentSearch(c);
    s.catch_up().unwrap();

    let done = Arc::new(AtomicBool::new(false));
    let writers: Vec<_> = (0..3)
        .map(|w| {
            let st = st.clone();
            thread::spawn(move || {
                for b in 0..20 {
                    bulk(&st, &format!("w{w}-b{b}"), "ember", 25);
                }
            })
        })
        .collect();
    let reader = {
        let (s, done) = (s.clone(), done.clone());
        thread::spawn(move || {
            let e = Expr::parse("ember").unwrap();
            while !done.load(Ordering::SeqCst) {
                s.query(&e, 10).unwrap();
                thread::sleep(Duration::from_millis(1)); // let writers in (busy handler is unfair)
            }
        })
    };
    writers.into_iter().for_each(|h| h.join().unwrap());
    done.store(true, Ordering::SeqCst);
    reader.join().unwrap();
    while s.catch_up().unwrap() > 0 {}
    assert_eq!(s.pending().unwrap(), 0);
    assert_eq!(count(&st, "ember"), 3 * 20 * 25);
}
