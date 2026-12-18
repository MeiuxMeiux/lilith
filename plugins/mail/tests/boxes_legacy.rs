//! The v6 migration is additive: a `mail_inbox` row written under v5 reads back unchanged
//! after v6, beside new mailbox rows.

use lilith_sdk::Plugin;
use lilith_store::Store;

fn split(sql: &str) -> Vec<String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    for line in sql.lines().filter(|l| !l.trim_start().starts_with("--")) {
        cur.push_str(line);
        cur.push('\n');
        let t = line.trim_end();
        if t.ends_with(';') && (!cur.contains("BEGIN") || t.ends_with("END;")) {
            out.push(std::mem::take(&mut cur));
        }
    }
    out
}

fn apply(store: &Store, version: impl Fn(u32) -> bool) {
    for src in mail::Mail::default()
        .migrations()
        .into_iter()
        .filter(|m| version(m.version))
    {
        for stmt in split(src.sql) {
            store.write(|c| c.execute(&stmt, [])).unwrap();
        }
    }
}

#[test]
fn v5_inbox_rows_survive_v6() {
    let store = Store::memory("mail").unwrap();
    apply(&store, |v| v <= 5);
    let old = "INSERT INTO mail_inbox (provider_id, from_addr, to_addr, subject, text_body,
        html_text, received_ms) VALUES ('old-1', 'a@nocturne.example', 'hello@nocturne.example',
        'Before mailboxes', 'kept', '', 1)";
    store.write(|c| c.execute(old, [])).unwrap();
    apply(&store, |v| v == 6);
    let q = "SELECT provider_id, subject, text_body FROM mail_inbox";
    let rows: Vec<(String, String, String)> = store.read(|c| c.all(q, [])).unwrap();
    assert_eq!(
        rows,
        [("old-1".into(), "Before mailboxes".into(), "kept".into())]
    );
    let q = "SELECT count(*) FROM mail_addresses";
    let n: Vec<(i64,)> = store.read(|c| c.all(q, [])).unwrap();
    assert_eq!(n[0].0, 0);
    let del = store.write(|c| c.execute("DELETE FROM mail_threads WHERE id = 1", []));
    assert!(del.is_ok(), "no row, no abort");
}
