//! L1-04 the admin service: issue, list, detail, revoke. The human key is in the issue
//! answer only: not in a row, an audit event or the database file.

use std::sync::{Arc, Mutex};

use crate::common;

use common::{Fx, NOW, PRODUCT, YEAR};
use licensing::{lease_for, signer, Error, Keys, NewKey, Terms};
use lilith_store::{AuditEvent, AuditSink, PluginStore};

type Seen = Arc<Mutex<Vec<AuditEvent>>>;

fn keys(fx: &Fx) -> (Keys, Seen) {
    let seen = Seen::default();
    let log = seen.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        log.lock().unwrap().push(AuditEvent {
            actor: e.actor.clone(),
            action: e.action.clone(),
            target: e.target.clone(),
            data: e.data.clone(),
        });
        Ok(())
    });
    let store = PluginStore::new(fx.store.clone(), "licensing_").unwrap();
    (Keys::new(store.with_audit(sink), Arc::new(|| NOW)), seen)
}

fn new(label: &str) -> NewKey {
    NewKey {
        product: PRODUCT.into(),
        plan: "studio".into(),
        seats: 2,
        expires: NOW + YEAR,
        label: label.into(),
    }
}

#[test]
fn list_and_detail_count_live_seats_and_carry_the_label() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    signer::ensure(&ctx, NOW).unwrap();
    let (svc, _) = keys(&fx);
    let a = svc.issue("owner", &new("  Spring order ")).unwrap();
    let b = svc.issue("owner", &new("")).unwrap();
    let typed = a.key.display();
    for dev in ["device-a", "device-a", "device-b"] {
        lease_for(&ctx, &typed, dev, Terms::default(), NOW).unwrap();
    }
    // Issued 60 days ago for 30 days + 7 grace: lapsed, so its seat is free again.
    let old = NOW - 60 * 86_400;
    lease_for(&ctx, &b.key.display(), "device-c", Terms::default(), old).unwrap();
    let all = svc.list().unwrap();
    let ids: Vec<&str> = all.iter().map(|k| k.key_id.as_str()).collect();
    assert_eq!(ids, [&b.key_id, &a.key_id], "newest first");
    assert_eq!((all[0].seats_used, all[0].label.as_str()), (0, ""));
    assert_eq!((all[1].seats_used, all[1].seats), (2, 2));
    assert_eq!(all[1].label, "Spring order");
    let (key, leases) = svc.detail(&a.key_id).unwrap();
    assert_eq!(key, all[1]);
    let devs: Vec<&str> = leases.iter().map(|l| l.device.as_str()).collect();
    assert_eq!(devs, ["device-b", "device-a", "device-a"]);
    assert!(leases.iter().all(|l| l.live));
    assert!(!svc.detail(&b.key_id).unwrap().1[0].live);
    assert!(matches!(svc.detail("none"), Err(Error::UnknownKey)));
}

#[test]
fn revoke_stops_renewal_once() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    signer::ensure(&ctx, NOW).unwrap();
    let (svc, seen) = keys(&fx);
    let k = svc.issue("owner", &new("")).unwrap();
    let typed = k.key.display();
    lease_for(&ctx, &typed, "device-a", Terms::default(), NOW).unwrap();
    svc.revoke("owner", &k.key_id, "refunded").unwrap();
    let again = lease_for(&ctx, &typed, "device-a", Terms::default(), NOW);
    assert!(matches!(again, Err(Error::Revoked)), "{again:?}");
    let row = &svc.list().unwrap()[0];
    assert_eq!(row.revoked_at, Some(NOW));
    assert_eq!(row.revoked_reason.as_deref(), Some("refunded"));
    let twice = svc.revoke("owner", &k.key_id, "");
    assert!(matches!(twice, Err(Error::Revoked)), "{twice:?}");
    let none = svc.revoke("owner", "none", "");
    assert!(matches!(none, Err(Error::UnknownKey)), "{none:?}");
    let log = seen.lock().unwrap();
    let acts: Vec<&str> = log.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(acts, ["licensing.issue", "licensing.revoke"]);
    assert!(log.iter().all(|e| e.target == k.key_id));
}

#[test]
fn bad_input_and_a_pasted_key_store_nothing() {
    let fx = Fx::new();
    let (svc, seen) = keys(&fx);
    let pasted = licensing::HumanKey::generate().unwrap().display();
    let bad = [
        NewKey {
            product: " ".into(),
            ..new("")
        },
        NewKey {
            plan: "p".repeat(65),
            ..new("")
        },
        NewKey {
            seats: 0,
            ..new("")
        },
        NewKey {
            seats: 100_001,
            ..new("")
        },
        NewKey {
            expires: NOW,
            ..new("")
        },
        new("line\nbreak"),
        new(&pasted),
    ];
    for n in &bad {
        let r = svc.issue("owner", n);
        assert!(matches!(r, Err(Error::Invalid(_))), "{n:?}: {r:?}");
    }
    assert!(svc.list().unwrap().is_empty() && seen.lock().unwrap().is_empty());
    assert!(matches!(svc.public_key(), Err(Error::NoSigner)));
    let public = signer::ensure(&fx.ctx(), NOW).unwrap();
    assert_eq!(svc.public_key().unwrap(), public);
}
