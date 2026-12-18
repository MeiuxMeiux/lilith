//! W5-11b sms webhooks on the live app (`--features sms`): signed with the vault secret
//! (none set, unsigned or tampered = 403, nothing written); STOP via the hook writes an
//! opt-out and a later send is refused. No provider is wired; nothing reaches egress.
//! W5-11c: the opt-out is stored only vault-sealed + indexed (`VaultNumbers`): no
//! plaintext number in any database file; the admin list shows the last four.
#![cfg(feature = "sms")]

use crate::rig;
use crate::sms_kit;

use std::sync::Arc;

use lilith_ledger::StoreLedger;
use lilith_plugin_sms::{Config, FakeProvider, Outgoing, Refusal, Sms, SmsError, State};
use lilithd::wire::sms::seal::VaultNumbers;
use rig::rig;
use sms_kit::{count, hook, KEY, TO};

#[tokio::test]
async fn hooks_are_signed_and_stop_refuses_later_sends() {
    let r = rig();
    r.booted.state.plugins.enable("sms").unwrap();
    let (c, _, _) = r.send(hook("/hook/inbound", TO, "STOP", Some(KEY))).await;
    assert_eq!(c, 403, "no vault secret yet");
    r.booted.vault.put("sms/hook_token", KEY).unwrap();
    assert_eq!(r.send(hook("/hook/inbound", TO, "STOP", None)).await.0, 403);
    let wrong = r
        .send(hook("/hook/inbound", TO, "STOP", Some(b"nocturne-other")))
        .await;
    assert_eq!(wrong.0, 403, "tampered");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM sms_optouts_sealed"), 0);
    let (c, _, text) = r.send(hook("/hook/inbound", TO, "STOP", Some(KEY))).await;
    assert_eq!(c, 200, "{text}");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM sms_optouts_sealed"), 1);

    // A later send through the library over the same store is refused (opted out).
    let store = r.booted.state.store.clone();
    let fake = Arc::new(FakeProvider::new(
        "acct-nocturne",
        &["lilith:nocturne:alerts"],
    ));
    let cfg = Config {
        account: "acct-nocturne".into(),
        ..Config::default()
    };
    let ledger = Arc::new(StoreLedger::new(store.clone()));
    let sms = Sms::new(
        lilithd::wire::sms::walled(&store),
        fake.clone(),
        ledger,
        Arc::new(VaultNumbers(r.booted.wiring.clone())),
        cfg,
        lilith_plugin_sms::system_clock(),
    );
    sms.set_state(State::Ok, "health", "fixture").unwrap();
    let m = Outgoing {
        idem_key: "after-stop".into(),
        to: TO.into(),
        purpose: "alerts".into(),
        body: "Nocturne: hello".into(),
    };
    assert!(matches!(
        sms.send(&m),
        Err(SmsError::Refused(Refusal::OptedOut))
    ));
    assert_eq!(fake.count(), 0);
    let listed = sms.optouts(50, 0).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].masked, "***0042");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM sms_outbox_to"), 1);
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM sms_outbox WHERE to_number <> ''"),
        0
    );
    drop(sms);
    let digits = TO.trim_start_matches('+').as_bytes();
    for f in sms_kit::files(&r.dir.path().join("data")) {
        let bytes = std::fs::read(&f).unwrap();
        let hit = bytes.windows(digits.len()).any(|w| w == digits);
        assert!(!hit, "plaintext number in {}", f.display());
    }
}
