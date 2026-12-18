//! W4-09: the database itself keeps machine drafts to news (a CHECK), so no code path
//! (or a direct insert) can file a machine feature.
mod common;

use common::*;
use lilith_plugin_desk::{Kind, Origin, State};
use lilith_store::params;

fn insert(r: &Rig, id: &str, kind: &str, origin: &str) -> lilith_store::Result<usize> {
    r.store.write(|c| {
        c.execute(
            "INSERT INTO desk_stories (id, kind, origin, state, author, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'draft', 'agent', 1, 1)",
            params![id, kind, origin],
        )
    })
}

#[test]
fn machine_drafts_are_news_only_in_the_database() {
    let r = rig("db_check");
    for k in ["feature", "column", "opinion", "guide"] {
        let e = insert(&r, &format!("m-{k}"), k, "machine").unwrap_err();
        assert!(e.to_string().contains("CHECK"), "{k}: {e}");
    }
    insert(&r, "m-news", "news", "machine").unwrap();
    insert(&r, "h-guide", "guide", "human").unwrap();
    assert!(insert(&r, "x", "rumour", "human").is_err(), "unknown kind");
    assert!(insert(&r, "y", "news", "robot").is_err(), "unknown origin");
    assert_eq!(r.count("desk_stories"), 2);
}

#[test]
fn machine_draft_files_news_straight_to_draft() {
    let r = rig("db_machine");
    let s = r
        .desk
        .machine_draft(BOT, "Nocturne 2.1 is out", &good_body())
        .unwrap();
    assert_eq!(
        (s.kind, s.origin, s.state),
        (Kind::News, Origin::Machine, State::Draft)
    );
    let e = r
        .desk
        .machine_draft(WRITER.replace('W', "X").as_str(), "x", &good_body());
    assert!(e.is_err(), "unknown member holds nothing");
}
