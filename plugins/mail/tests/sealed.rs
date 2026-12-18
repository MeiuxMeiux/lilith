//! M8-04c: outbox and suppressions hold no plaintext address after send, suppress and
//! backfill; legacy rows are sealed idempotently and suppression still holds by hash.

use crate::common;

use common::{block_on, hook, msg, Fx, NOW};
use lilith_store::params;
use mail::hooks::{suppress, Kind};
use mail::send::{backfill, drain, enqueue, outbox, Limits, Status, Stream};

const A: &str = "reader@nocturne.example";
const B: &str = "night.owl@nocturne.example";

/// `quote()` of every column of every row of the outbox, suppression and list tables.
fn dump(fx: &Fx, tables: &[&str]) -> String {
    let mut out = String::new();
    for t in tables {
        let cq = "SELECT name FROM pragma_table_info(?1)";
        let cols: Vec<(String,)> = fx.store.read(|c| c.all(cq, [t])).unwrap();
        let expr: Vec<String> = cols.iter().map(|(c,)| format!("quote(\"{c}\")")).collect();
        let sql = format!("SELECT {} FROM \"{t}\"", expr.join(" || '|' || "));
        let rows: Vec<(String,)> = fx.store.read(|c| c.all(&sql, [])).unwrap();
        out += &format!("{t}: {rows:?}\n");
    }
    out
}

const ALL: [&str; 6] = [
    "mail_outbox",
    "mail_suppressions",
    "mail_lists",
    "mail_subscribers",
    "mail_subscriptions",
    "mail_consent",
];

fn assert_clean(d: &str) {
    let low = d.to_lowercase();
    for e in [A, B] {
        let hex: String = e.bytes().map(|b| format!("{b:02x}")).collect();
        assert!(!low.contains(e) && !low.contains(&hex), "{e} in dump:\n{d}");
    }
}

/// A row as written before 0004: plaintext `to_addr`, no sealed column.
fn legacy_outbox(fx: &Fx, key: &str, to: &str) {
    let q = "INSERT INTO mail_outbox (idem_key, stream, to_addr, from_addr, subject, text_body,
        status, created_ms, updated_ms) VALUES (?1, 'transactional', ?2, 'hello@x.example',
        'Hi', 'Hi', 'queued', 1, 1)";
    fx.store.write(|c| c.execute(q, params![key, to])).unwrap();
}

fn legacy_suppression(fx: &Fx, addr: &str, active: i64) {
    let q = "INSERT INTO mail_suppressions (addr, active, reason, created_ms)
        VALUES (?1, ?2, ?3, 1)";
    let why = if active == 1 { "manual" } else { "unsuppress" };
    fx.store
        .write(|c| c.execute(q, params![addr, active, why]))
        .unwrap();
}

#[test]
fn no_plaintext_address_after_send_suppress_and_backfill() {
    let fx = Fx::new();
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("s-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    let d = block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    assert_eq!(d.sent, 1);
    hook(
        &fx,
        Kind::Events,
        include_str!("fixtures/hooks/complaint.json"),
    );
    let mut m = msg("s-2", Stream::Transactional);
    m.to = B.into();
    enqueue(&fx.ctx(), &fx.sealer, &m, NOW).unwrap();
    suppress::suppress(
        &fx.ctx(),
        &fx.sealer,
        B,
        suppress::Reason::Manual,
        None,
        NOW,
    )
    .unwrap();
    suppress::unsuppress(&fx.ctx(), &fx.sealer, B, NOW + 1).unwrap();
    legacy_outbox(&fx, "old-1", "Night.Owl@nocturne.example ");
    backfill::run(&fx.ctx(), &fx.sealer, 1, NOW).unwrap();
    assert_clean(&dump(&fx, &ALL));
}

#[test]
fn backfill_seals_legacy_rows_and_twice_is_a_noop() {
    let fx = Fx::new();
    for i in 0..3 {
        legacy_outbox(&fx, &format!("old-{i}"), B);
    }
    legacy_suppression(&fx, A, 1);
    let first = backfill::run(&fx.ctx(), &fx.sealer, 2, NOW).unwrap();
    assert_eq!((first.outbox, first.suppressions), (3, 1));
    let d1 = dump(&fx, &ALL);
    let again = backfill::run(&fx.ctx(), &fx.sealer, 2, NOW + 5).unwrap();
    assert_eq!(again, Default::default());
    assert_eq!(dump(&fx, &ALL), d1, "second run changed nothing");
    // Outbox legacy plaintext is blanked; the frozen legacy suppression row (0002) keeps
    // its text (keeper item) but only the sealed copy is ever matched.
    assert_clean(&dump(&fx, &["mail_outbox"]));
    assert!(suppress::is_suppressed(&fx.ctx(), &fx.sealer, A).unwrap());
    let rows: Vec<(i64,)> = fx
        .store
        .read(|c| c.all("SELECT COUNT(*) FROM mail_suppressions", []))
        .unwrap();
    assert_eq!(rows[0].0, 2, "legacy row kept + one sealed copy");
}

#[test]
fn a_legacy_suppression_holds_sealed_rows_once_backfilled_in_order() {
    let fx = Fx::new();
    legacy_suppression(&fx, B, 1);
    legacy_suppression(&fx, B, 0); // lifted later: the copy must keep that order
    legacy_suppression(&fx, A, 1);
    legacy_outbox(&fx, "old-a", "Reader@Nocturne.example");
    legacy_outbox(&fx, "old-b", B);
    // A sealed row queued after the legacy suppression, before any backfill ran: only
    // the hash match (sealed copy appended by the drain's backfill) can hold it.
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("new-a", Stream::Transactional),
        NOW,
    )
    .unwrap();
    let d = block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    assert_eq!(d.sent, 1, "only B goes out: {d:?}");
    let body = fx.egress.seen.lock().unwrap()[0].body.clone().unwrap();
    assert!(String::from_utf8(body).unwrap().contains(B));
    for k in ["old-a", "new-a"] {
        assert_eq!(
            outbox::status(&fx.ctx(), k).unwrap(),
            Some(Status::Held),
            "{k}"
        );
    }
    assert!(!suppress::is_suppressed(&fx.ctx(), &fx.sealer, B).unwrap());
}
