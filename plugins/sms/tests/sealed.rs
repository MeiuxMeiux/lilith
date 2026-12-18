//! W5-11c numbers at rest: after STOP + send + inbound + START, no plaintext number is in
//! any database file (byte scan for the canary); lookups by keyed index still refuse an
//! opted-out send and START re-allows; admin list masks to the last four; a sealer with
//! another key is refused (error, never plaintext, never a silent opt-out miss).

use crate::common;

use std::sync::Arc;

use common::sealer::MemSealer;
use common::*;
use lilith_plugin_sms::{sig, Outgoing, Refusal, Sms, SmsError, Webhook};

const URL: &str = "https://nocturne.example/p/sms/inbound";
/// The canary: a Nocturne fixture number searched for byte by byte.
const CANARY: &str = "+15550177731";

fn inbound(s: &Sms, from: &str, body: &str) {
    let p = params(from, body);
    let signature = sig::sign(SECRET, URL, &p);
    let wh = Webhook {
        url: URL,
        params: &p,
        signature: Some(&signature),
    };
    s.inbound(&|m| sig::tag_with(SECRET, m), &wh, |_| Ok(()))
        .unwrap();
}

fn to(key: &str, number: &str) -> Outgoing {
    Outgoing {
        to: number.into(),
        ..msg(key)
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn no_plaintext_number_in_the_db_after_stop_send_inbound_start() {
    let r = rig();
    let s = r.ready();
    s.send(&to("first", CANARY)).unwrap();
    inbound(&s, CANARY, "STOP");
    let e = s.send(&to("after-stop", CANARY)).unwrap_err();
    assert!(matches!(e, SmsError::Refused(Refusal::OptedOut)), "{e}");
    assert!(s.is_opted_out(CANARY).unwrap());
    inbound(&s, CANARY, "hello there");
    let listed = s.optouts(50, 0).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].masked, "***7731");
    assert_eq!(listed[0].action, "out");
    inbound(&s, CANARY, "START");
    s.send(&to("after-start", CANARY)).unwrap();
    assert_eq!(
        r.fake.count(),
        2,
        "the refused send never reached the provider"
    );
    drop(s);
    r.store
        .write(|t| t.execute("PRAGMA wal_checkpoint(TRUNCATE)", []).map(|_| ()))
        .ok();
    let digits = CANARY.trim_start_matches('+');
    let mut scanned = 0;
    for entry in std::fs::read_dir(r.dir.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        scanned += bytes.len();
        assert!(
            !contains(&bytes, digits.as_bytes()),
            "plaintext number at rest"
        );
    }
    assert!(scanned > 0);
    let blank: (i64,) = r
        .store
        .read(|t| t.one("SELECT COUNT(*) FROM sms_outbox WHERE to_number <> ''", []))
        .unwrap();
    assert_eq!(blank.0, 0);
}

#[test]
fn a_sealer_with_another_key_is_refused_never_plaintext() {
    let r = rig();
    let s = r.ready();
    inbound(&s, CANARY, "STOP");
    let c = r.clock.clone();
    let other = Sms::new(
        r.walled(),
        r.fake.clone(),
        Arc::new(r.ledger.clone()),
        Arc::new(MemSealer::new()),
        config(),
        Arc::new(move || c.load(std::sync::atomic::Ordering::SeqCst)),
    );
    let digits = CANARY.trim_start_matches('+');
    let errs = [
        other.optouts(50, 0).map(|_| ()).unwrap_err(),
        other.is_opted_out(CANARY).map(|_| ()).unwrap_err(),
        other
            .send(&to("other-key", CANARY))
            .map(|_| ())
            .unwrap_err(),
    ];
    for e in errs {
        assert!(matches!(e, SmsError::Seal(_)), "{e}");
        assert!(!e.to_string().contains(digits), "{e}");
    }
    assert_eq!(r.fake.count(), 0);
    // The right key still sees the opt-out.
    assert!(s.is_opted_out(CANARY).unwrap());
}

#[test]
fn a_blob_from_another_key_fails_to_open() {
    let (a, b) = (MemSealer::new(), MemSealer::new());
    let (_, ct) = lilith_plugin_sms::seal::seal(&a, CANARY).unwrap();
    assert_eq!(lilith_plugin_sms::seal::open(&a, &ct).unwrap(), CANARY);
    let e = lilith_plugin_sms::seal::open(&b, &ct).unwrap_err();
    assert!(matches!(e, SmsError::Seal(_)), "{e}");
}

#[test]
fn sealed_tables_refuse_update_delete_and_new_plaintext() {
    let r = rig();
    let s = r.ready();
    s.send(&msg("row")).unwrap();
    inbound(&s, TO, "STOP");
    for sql in [
        "UPDATE sms_outbox_to SET to_idx = to_idx",
        "DELETE FROM sms_outbox_to WHERE outbox_id > 0",
        "UPDATE sms_seal_check SET set_ms = 0",
        "DELETE FROM sms_seal_check WHERE seq > 0",
        "INSERT INTO sms_optouts (number, action, source, set_ms)
         VALUES ('+15550100001', 'in', 'admin', 0)",
        "INSERT INTO sms_outbox (idem_key, to_number, purpose, body, status, created_ms,
         updated_ms) VALUES ('plain', '+15550100001', 'alerts', 'x', 'queued', 0, 0)",
    ] {
        let e = r.store.write(|t| t.execute(sql, [])).unwrap_err();
        assert!(e.to_string().contains("sms_"), "{sql}: {e}");
    }
}
