//! Repoint on recorded fixtures: the token rides as a vault ref swapped host-side (the
//! plugin never holds it), a confirmed answer stores old/new with one audit event, and
//! every refusal (show-only, bad URL, unlisted host, provider error, drift) stores nothing.

use crate::common;

use common::{coin, rig, HOST};
use lilith_plugin_coin::repoint::repoint;
use lilith_plugin_coin::{Error, TOKEN};

const TONIGHT: &str = "https://nocturne.example/tonight";

#[tokio::test]
async fn confirmed_repoint_is_stored_and_audited_with_old_and_new() {
    let r = rig("coin_ok");
    r.svc
        .put("owner", &coin("brass", &format!("https://{HOST}")))
        .unwrap();
    let got = repoint(&r.svc, &r.egress, "owner", "brass", TONIGHT)
        .await
        .unwrap();
    assert_eq!(got.old, "https://nocturne.example/listen");
    assert_eq!(got.destination, TONIGHT);
    assert_eq!(r.svc.get("brass").unwrap().destination, TONIGHT);
    let hist = r.svc.history("brass").unwrap();
    assert_eq!(hist.len(), 1);
    assert_eq!(
        (hist[0].0.as_str(), hist[0].1.as_str()),
        (got.old.as_str(), TONIGHT)
    );
    assert_eq!(r.actions(), ["coin.set", "coin.repoint"]);
    let ev = r.events.lock().unwrap()[1].clone();
    assert!(
        ev.data
            .contains("\"old\":\"https://nocturne.example/listen\""),
        "{}",
        ev.data
    );
    assert!(ev.data.contains(TONIGHT));
    let seen = r.wire.seen.lock().unwrap();
    let (url, headers, refs) = &seen[0];
    assert_eq!(url, &format!("https://{HOST}/api/keys/repoint"));
    assert_eq!(refs, &[format!("Bearer lilith-secret-ref:{TOKEN}")]);
    let flat = format!("{headers:?}");
    assert!(!flat.contains(common::FAKE) && !flat.to_lowercase().contains("authorization"));
}

#[tokio::test]
async fn show_only_coin_never_calls_out() {
    let r = rig("coin_show");
    let mut c = coin("brass", &format!("https://{HOST}"));
    c.token = None;
    r.svc.put("owner", &c).unwrap();
    let e = repoint(&r.svc, &r.egress, "owner", "brass", TONIGHT).await;
    assert!(matches!(e, Err(Error::ShowOnly)), "{e:?}");
    assert_eq!(r.sent(), 0);
}

#[tokio::test]
async fn refusals_store_nothing() {
    let r = rig("coin_refuse");
    let other = "https://other.nocturne.example";
    for (slug, base) in [
        ("ok", format!("https://{HOST}")),
        ("drift", format!("https://{HOST}/drift")),
        ("down", format!("https://{HOST}/down")),
        ("revoked", format!("https://{HOST}/revoked")),
        ("unlisted", other.to_string()),
    ] {
        r.svc.put("owner", &coin(slug, &base)).unwrap();
    }
    let bad = [
        "http://nocturne.example/",
        "https://10.0.0.1/",
        "https://localhost/x",
    ];
    for to in bad {
        let e = repoint(&r.svc, &r.egress, "owner", "ok", to).await;
        assert!(matches!(e, Err(Error::Bad(_))), "{to}: {e:?}");
    }
    assert_eq!(r.sent(), 0, "bad urls never reach egress");
    let e = repoint(&r.svc, &r.egress, "owner", "nope", TONIGHT).await;
    assert!(matches!(e, Err(Error::Missing)));
    let e = repoint(&r.svc, &r.egress, "owner", "drift", TONIGHT).await;
    assert!(matches!(e, Err(Error::Shape(_))), "{e:?}");
    let e = repoint(&r.svc, &r.egress, "owner", "down", TONIGHT).await;
    assert!(matches!(e, Err(Error::Status(500))), "{e:?}");
    let e = repoint(&r.svc, &r.egress, "owner", "revoked", TONIGHT).await;
    assert!(matches!(e, Err(Error::Status(401))), "{e:?}");
    let e = repoint(&r.svc, &r.egress, "owner", "unlisted", TONIGHT).await;
    assert!(matches!(e, Err(Error::Egress(_))), "{e:?}");
    for slug in ["drift", "down", "revoked", "unlisted"] {
        assert_eq!(
            r.svc.get(slug).unwrap().destination,
            "https://nocturne.example/listen"
        );
        assert!(r.svc.history(slug).unwrap().is_empty());
    }
    assert!(!r.actions().contains(&"coin.repoint".to_string()));
}

#[test]
fn settings_are_checked() {
    let r = rig("coin_set");
    let base = format!("https://{HOST}");
    let mut c = coin("brass", &base);
    c.token = Some("some_other_secret".into());
    assert!(
        r.svc.put("owner", &c).is_err(),
        "only the declared vault name"
    );
    let mut c = coin("brass", "http://coins.nocturne.example");
    assert!(r.svc.put("owner", &c).is_err(), "provider must be https");
    c = coin("brass", &base);
    c.front = Some("https://cdn.nocturne.example/f.png".into());
    assert!(
        r.svc.put("owner", &c).is_err(),
        "faces are media library paths"
    );
    c = coin("Brass Coin", &base);
    assert!(r.svc.put("owner", &c).is_err(), "slug");
    let ok = r.svc.put("owner", &coin("brass", &base)).unwrap();
    let public = ok.public().to_string();
    assert!(!public.contains(TOKEN) && public.contains("https://coins.nocturne.example/noct"));
}
