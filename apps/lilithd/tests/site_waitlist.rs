#![cfg(all(feature = "content", feature = "mail"))]
//! BETA-SITE-02: the waitlist, end to end. The imported sample site's `/waitlist` page
//! links to the mail plugin's subscribe form (list `waitlist`, Anansi stack, double
//! opt-in). With no Postmark key in the vault, a human submit leaves the subscriber
//! `pending` and the confirm mail `queued` in the outbox (never attempted): no egress
//! call, no ledger row. Temp dir, replay-only egress with no recorded fixtures.

mod anansi_kit;
use crate::rig;

use std::path::Path;
use std::sync::Arc;

use anansi_kit::{clock, count, post, req, with, HUMAN_MS};
use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Portable, RenderCfg};
use lilith_plugin_mail::lists::form::SUBSCRIBED_TYPE;
use lilith_plugin_mail::lists::{Lists, VaultSealer};
use lilithd::wire::now_ms;
use rig::Rig;

const PEER: &str = "203.0.113.21";
const FORM_HREF: &str = "/p/mail/lists/subscribe?list=waitlist";

/// Mail on with list `waitlist`, content on with fixtures/nocturne-site imported.
async fn site() -> Rig {
    let r = anansi_kit::rig();
    let (plugins, host) = r.booted.wiring.get().unwrap();
    let scoped = plugins.scoped("mail", host).unwrap();
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).unwrap();
    let l = Lists::new(&sealer);
    l.ensure_list(&ctx, "waitlist", "Nocturne waitlist", now_ms())
        .unwrap();
    drop(ctx);

    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne-site");
    let folder = r.dir.path().join("import");
    assert_eq!(convert(&fixture, &folder).unwrap(), 6);
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let port = Portable::new(r.booted.state.store.clone(), clock, RenderCfg::default());
    assert_eq!(port.import(&folder).unwrap().added.len(), 6);
    r
}

/// The hidden and visible inputs (name, value) of the form page at `href`.
async fn form_fields(r: &Rig, href: &str) -> Vec<(String, String)> {
    let (code, _, html) = r.send(req("GET", href, PEER, None, "")).await;
    assert_eq!(code, 200, "{html}");
    let attr = |tag: &str, a: &str| {
        let key = format!("{a}=\"");
        let i = tag.find(&key)? + key.len();
        Some(tag[i..].split('"').next()?.to_string())
    };
    html.split("<input ")
        .skip(1)
        .filter_map(|t| Some((attr(t, "name")?, attr(t, "value")?)))
        .collect()
}

#[tokio::test]
async fn waitlist_signup_is_pending_with_a_queued_confirm_and_no_egress_or_ledger() {
    let r = site().await;
    assert!(r.booted.vault.list().unwrap().is_empty(), "no Postmark key");
    let ledger = "SELECT COUNT(*) FROM ledger_entries";
    assert_eq!(count(&r, ledger), 0);

    let (code, _, page) = r.call("GET", "/waitlist", None, false, None).await;
    assert_eq!(code, 200);
    let page = page.replace("&#x2f;", "/").replace("&#x3d;", "=");
    assert!(page.contains(&format!("href=\"{FORM_HREF}\"")), "{page}");

    let fields = form_fields(&r, FORM_HREF).await;
    assert!(
        fields.contains(&("list".into(), "waitlist".into())),
        "{fields:?}"
    );
    clock().advance(HUMAN_MS);
    let got = post(
        &r,
        PEER,
        None,
        &with(fields, "email", "reader@nocturne.test"),
    )
    .await;
    assert_eq!((got.0, got.1.as_str()), (200, SUBSCRIBED_TYPE));
    // OH-08c: with the site on, the one success answer wears the site chrome.
    assert!(got.2.contains("<h1>Check your inbox</h1>") && got.2.contains("<header"));

    let q = "SELECT COUNT(*) FROM mail_subscriptions WHERE status = 'pending'";
    assert_eq!(count(&r, q), 1, "one pending subscriber");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM mail_subscriptions"), 1);
    let q = "SELECT COUNT(*) FROM mail_outbox WHERE status = 'queued' AND idem_key LIKE 'optin:%' \
             AND attempts = 0 AND provider_id IS NULL AND last_error IS NULL AND sent_ms IS NULL";
    assert_eq!(
        count(&r, q),
        1,
        "confirm mail sits in the outbox, never attempted"
    );
    assert_eq!(count(&r, "SELECT COUNT(*) FROM mail_outbox"), 1);
    assert_eq!(count(&r, ledger), 0, "ledger untouched");
    assert!(
        !r.dir.path().join("fixtures").exists(),
        "no recorded egress replayed"
    );
}
