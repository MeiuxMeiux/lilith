//! Share revoke is owner-scoped (a manager may revoke any), and create/revoke land in the
//! host audit sink once each, inside the same write.

use std::sync::{Arc, Mutex};

use lilith_echo::share::ShareError;
use lilith_store::{AuditEvent, AuditSink};

type Log = Arc<Mutex<Vec<(String, String, String)>>>;

fn audited() -> (lilith_echo::Shares, Log) {
    let (s, _, _) = super::share::rig();
    let log: Log = Arc::default();
    let l = log.clone();
    let sink: AuditSink = Arc::new(move |_c, e: &AuditEvent| {
        let row = (e.actor.clone(), e.action.clone(), e.target.clone());
        l.lock().unwrap().push(row);
        Ok(())
    });
    (s.with_audit(sink), log)
}

#[test]
fn only_the_creator_or_a_manager_revokes() {
    let (s, log) = audited();
    let m = s.mint("/notes/first", None, "u1").unwrap();
    assert_eq!(s.revoke(&m.id, "u2", false), Err(ShareError::NotFound));
    assert!(s.resolve(&m.token).unwrap().is_some(), "still live");
    s.revoke(&m.id, "u1", false).unwrap();
    assert_eq!(s.resolve(&m.token).unwrap(), None);
    s.revoke(&m.id, "u1", false).unwrap();

    let other = s.mint("/notes/second", None, "u1").unwrap();
    s.revoke(&other.id, "boss", true).unwrap();
    assert_eq!(s.resolve(&other.token).unwrap(), None);

    let got = log.lock().unwrap().clone();
    let t = |id: &str| format!("echo_shares/{id}");
    assert_eq!(
        got,
        vec![
            ("u1".into(), "echo.share.create".into(), t(&m.id)),
            ("u1".into(), "echo.share.revoke".into(), t(&m.id)),
            ("u1".into(), "echo.share.create".into(), t(&other.id)),
            ("boss".into(), "echo.share.revoke".into(), t(&other.id)),
        ],
        "one row per change; a refused or repeat revoke writes none"
    );
}
