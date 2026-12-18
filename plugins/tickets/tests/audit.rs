//! SEC-T11 event hook: `Book::file_with` asks the hook for the filing's audit event,
//! which the store handle's host sink appends in the same write; a refused (or missing)
//! sink rolls everything back; the public events carry ids, the number and the reporter
//! kind only.
use crate::common;
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod media;

use common::*;
use image::ImageFormat;
use lilith_media::prepare;
use lilith_plugin_tickets::book::decode_shot;
use std::sync::Arc;

use lilith_plugin_tickets::web::audit::{chain_rows, events, filing, Filed};
use lilith_plugin_tickets::{Error, Reporter};
use lilith_storage::LocalStore;
use lilith_store::AuditSink;

fn shot() -> lilith_media::Prepared {
    let png = media::bytes(&media::gradient(32, 24), ImageFormat::Png);
    prepare(&decode_shot(&png).unwrap()).unwrap()
}

#[test]
fn hook_event_reaches_the_host_sink_with_the_rows() {
    let dir = tempfile::tempdir().unwrap();
    let objects = LocalStore::new(dir.path()).unwrap();
    let (sink, got) = recorder();
    let b = book_on(&store("audit-hook"), Some(sink));
    let mut seen = None;
    let t = b
        .file_with(
            &objects,
            &new_ticket(),
            &[shot(), shot()],
            u64::MAX,
            |t, rows| {
                seen = Some((t.id.clone(), rows.len()));
                Some(filing(t, rows))
            },
        )
        .unwrap();
    assert_eq!(seen, Some((t.id.clone(), 2)));
    let got = got.lock().unwrap().clone();
    assert_eq!(got.len(), 1, "one staged event per filing");
    let rows = chain_rows(&got[0]);
    let actions: Vec<&str> = rows.iter().map(|r| r.action.as_str()).collect();
    assert_eq!(
        actions,
        ["tickets.create", "tickets.attach", "tickets.attach"]
    );
}

#[test]
fn a_refused_audit_rolls_the_filing_back() {
    let dir = tempfile::tempdir().unwrap();
    let objects = LocalStore::new(dir.path()).unwrap();
    let down: AuditSink = Arc::new(|_c, _e| Err(lilith_store::Error::Refused("down".into())));
    for b in [
        book("audit-nosink"),
        book_on(&store("audit-down"), Some(down)),
    ] {
        let r = b.file_with(&objects, &new_ticket(), &[], u64::MAX, |t, rows| {
            Some(filing(t, rows))
        });
        assert!(matches!(r, Err(Error::Store(_))), "{r:?}");
        let none = b.list(true).unwrap().is_empty();
        assert!(none, "no ticket survives a refused audit");
    }
}

#[test]
fn events_hold_no_user_text_and_hide_the_anon_hash() {
    let dir = tempfile::tempdir().unwrap();
    let objects = LocalStore::new(dir.path()).unwrap();
    let b = book("audit-events");
    let mut t = new_ticket();
    t.reporter = Reporter::anonymous("raw-token");
    let filed = b.file(&objects, &t, &[shot()], u64::MAX).unwrap();
    let rows = b.attachments(&filed.id).unwrap();
    let ev = events(&filed, &rows);
    let one = |action, attachment| Filed {
        action,
        ticket: &filed.id,
        number: filed.number,
        reporter: "anon",
        attachment,
    };
    let want = [
        one("tickets.create", None),
        one("tickets.attach", Some(&rows[0].id)),
    ];
    assert_eq!(ev, want);
    let dump = format!("{ev:?}");
    for leak in [
        "Nocturne",
        "Steps",
        "listen",
        "raw-token",
        &rows[0].media_key,
    ] {
        assert!(!dump.contains(leak), "{leak} in {dump}");
    }
    let member = b.file(&objects, &new_ticket(), &[], u64::MAX).unwrap();
    assert_eq!(events(&member, &[])[0].reporter, "member-ada");
}
