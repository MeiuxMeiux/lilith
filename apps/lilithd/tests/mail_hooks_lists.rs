#![cfg(feature = "mail")]
//! W1-06b: the mail webhook + public list routes are wired to host runners. A disabled
//! plugin yields `Failed` (the wiring path); an enabled plugin reaches the plugin
//! handlers, which suppress a spam complaint and refuse a bad unsubscribe token. The
//! suppressed address is stored only as ciphertext. No network (replay-only egress).

use crate::rig;

use lilith_plugin_mail::hooks::{self, Kind};
use lilith_plugin_mail::lists::{self, Action, Sealer, VaultSealer};
use lilithd::wire::mail::{hook, list};
use lilithd::wire::now_ms;
use rig::rig;

const COMPLAINT: &str = include_str!("../../../plugins/mail/tests/fixtures/hooks/complaint.json");

#[test]
fn runners_are_unwired_until_the_plugin_is_enabled() {
    let r = rig();
    let now = now_ms();
    let h = hook(
        &r.booted.wiring,
        hooks::Call {
            secret: "x".into(),
            kind: Kind::Events,
            body: b"{}".to_vec(),
        },
        now,
    );
    assert_eq!(h, hooks::Reply::Failed, "disabled mail has no context");
    let l = list(
        &r.booted.wiring,
        lists::Call {
            action: Action::Unsubscribe,
            token: "x".into(),
            ip: None,
        },
        now,
    );
    assert_eq!(l, lists::Reply::Failed, "disabled mail has no context");
}

#[test]
fn a_complaint_webhook_suppresses_the_address_through_host_wiring() {
    let r = rig();
    r.booted.state.plugins.enable("mail").unwrap();
    let now = now_ms();

    // The provider's webhook secret is minted once through the scoped context.
    let secret = {
        let (plugins, host) = r.booted.wiring.get().unwrap();
        let scoped = plugins.scoped("mail", host).unwrap();
        hooks::secret::create(&scoped.ctx(), now)
            .unwrap()
            .expect("secret is shown once")
    };

    // Through the host runner (not the plugin directly): a spam complaint is Accepted.
    let reply = hook(
        &r.booted.wiring,
        hooks::Call {
            secret,
            kind: Kind::Events,
            body: COMPLAINT.as_bytes().to_vec(),
        },
        now,
    );
    assert_eq!(reply, hooks::Reply::Accepted);

    // It leaves a suppression whose sealed address is never empty and opens to the
    // complaint's reader; the plaintext address is never stored.
    let (plugins, host) = r.booted.wiring.get().unwrap();
    let scoped = plugins.scoped("mail", host).unwrap();
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).unwrap();
    let q = "SELECT addr_sealed, active, reason FROM mail_suppressions ORDER BY id";
    let rows: Vec<(Vec<u8>, i64, String)> = r.booted.state.store.read(|c| c.all(q, [])).unwrap();
    assert!(!rows.is_empty(), "a complaint leaves a suppression");
    assert!(
        rows.iter().all(|row| !row.0.is_empty()),
        "sealed address never empty"
    );
    let opened: Vec<String> = rows
        .iter()
        .map(|row| String::from_utf8(sealer.open(&row.0).unwrap()).unwrap())
        .collect();
    assert!(
        opened.iter().any(|a| a == "reader@nocturne.example"),
        "{opened:?}"
    );
}

#[test]
fn a_bad_unsubscribe_token_is_refused_by_the_list_handler() {
    let r = rig();
    r.booted.state.plugins.enable("mail").unwrap();
    // Reaching Refused (not the Failed of an unattached host) proves the list runner is
    // wired into mail::lists::handle.
    let reply = list(
        &r.booted.wiring,
        lists::Call {
            action: Action::Unsubscribe,
            token: "not-a-real-token".into(),
            ip: None,
        },
        now_ms(),
    );
    assert_eq!(reply, lists::Reply::Refused);
}
