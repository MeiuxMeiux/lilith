//! W4-03f: comments search catch-up off the change log watermark. A row written with a
//! stamp older than anything indexed is found on the next query (no rebuild), an edit is
//! reflected, hidden/held/shadow stay out through the join, and FTS syntax in user text
//! is inert (Expr::parse is the only way into MATCH).

mod common;

use common::{rig_on, say, store, text, ADA};
use lilith_plugin_community::search::CommentSearch;
use lilith_search::{Expr, Searchable};
use lilith_store::{params, Store};

fn find(s: &CommentSearch, q: &str) -> Vec<String> {
    let Some(e) = Expr::parse(q) else {
        return Vec::new();
    };
    s.query(&e, 50).unwrap().into_iter().map(|h| h.id).collect()
}

/// A comment slipped in by plain SQL with a stamp from long ago.
fn sneak(st: &Store, id: &str, t: &str, stamp: i64) {
    let body = serde_json::to_string(&text(t)).unwrap();
    let ins = "INSERT INTO community_comments (id, node_id, depth, author_id, body, created_at)
               VALUES (?1, 'docs', 1, ?2, ?3, ?4)";
    st.write(|k| k.execute(ins, params![id, ADA, body, stamp]))
        .unwrap();
}

#[test]
fn old_stamp_found_edit_reflected_without_rebuild() {
    let st = store("search_old_stamp");
    let (c, clock) = rig_on(st.clone(), &[ADA]);
    c.set_comments("docs", true).unwrap();
    let s = CommentSearch(c.clone());
    let a = say(&c, "docs", None, "the lantern path");
    assert_eq!(find(&s, "lantern"), vec![a.clone()]);

    sneak(&st, "old-1", "quietwick by the door", 1);
    assert_eq!(find(&s, "quietwick"), vec!["old-1".to_string()]);

    clock.advance(1_000);
    c.edit(&a, ADA, &text("now a cinder")).unwrap();
    assert_eq!(find(&s, "cinder"), vec![a.clone()]);
    assert!(find(&s, "lantern").is_empty(), "old text gone");
    c.delete(&a, ADA).unwrap();
    assert!(find(&s, "cinder").is_empty(), "deleted gone");
    assert_eq!(s.pending().unwrap(), 0);
    let n = "SELECT COUNT(*) FROM sqlite_master WHERE name GLOB 'community_fts_[0-9]*'";
    let fts = st.read(|k| k.one::<(i64,)>(n, [])).unwrap().0;
    assert!(fts >= 1, "no rebuild needed");
    let rebuilt = "SELECT COUNT(*) FROM sqlite_master WHERE name = 'community_fts_2'";
    assert_eq!(st.read(|k| k.one::<(i64,)>(rebuilt, [])).unwrap().0, 0);
}

#[test]
fn hidden_held_shadow_filtered_by_the_join() {
    let st = store("search_filter");
    let (c, _) = rig_on(st.clone(), &[ADA]);
    c.set_comments("docs", true).unwrap();
    let s = CommentSearch(c.clone());
    let ids: Vec<String> = (0..4)
        .map(|i| say(&c, "docs", None, &format!("ember number{i}")))
        .collect();
    assert_eq!(find(&s, "ember").len(), 4);
    let set = |col: &str, id: &str| {
        let sql = format!("UPDATE community_comments SET {col} WHERE id = ?1");
        st.write(|k| k.execute(&sql, [id])).unwrap();
    };
    set("hidden_at = 5", &ids[0]);
    set("status = 'held'", &ids[1]);
    set("shadow = 1", &ids[2]);
    assert_eq!(find(&s, "ember"), vec![ids[3].clone()]);
    set("hidden_at = NULL", &ids[0]);
    let mut back = find(&s, "ember");
    back.sort();
    let mut want = vec![ids[0].clone(), ids[3].clone()];
    want.sort();
    assert_eq!(back, want, "unhide shows again");
}

#[test]
fn fts_syntax_in_user_text_is_inert() {
    let st = store("search_inert");
    let (c, _) = rig_on(st, &[ADA]);
    c.set_comments("docs", true).unwrap();
    let s = CommentSearch(c.clone());
    let a = say(&c, "docs", None, "NEAR title x");
    for q in [
        "\"*NEAR(", "title:x", "a OR", "(", "\"", "NOT", "*", "-x", "^a", "",
    ] {
        if let Some(e) = Expr::parse(q) {
            s.query(&e, 50).unwrap();
        }
    }
    assert_eq!(find(&s, "NEAR("), vec![a]);
}
