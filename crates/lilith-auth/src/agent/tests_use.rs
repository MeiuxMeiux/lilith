//! Using a token: revoke, expiry, bad credentials, live minter, audit, no plaintext.

use super::tests_rig::{rig, NoAudit, Rig, DAY, MIN};
use super::*;
use crate::rbac;

const LAST_USED: &str = "SELECT COALESCE(SUM(last_used_ms), 0) FROM agent_tokens";

fn used(r: &Rig) -> usize {
    let is_use = |e: &&Event| matches!(e, Event::Used { .. });
    r.events().iter().filter(is_use).count()
}

#[test]
fn valid_token_yields_a_scoped_non_human_principal() {
    let r = rig();
    let m = r.mint(&[Scope::ContentView]);
    let p = r.verify(&m.token, Scope::ContentView).unwrap();
    assert_eq!((p.token, p.minted_by), (m.id, r.admin));
    let got = r.verify(&m.token, Scope::ContentEdit);
    assert!(
        matches!(got, Err(Error::NotGranted(Scope::ContentEdit))),
        "{got:?}"
    );
    let hdr = format!("Bearer {}", m.token);
    assert_eq!(from_auth_header(&hdr), Some(m.token.as_str()));
    assert_eq!(from_auth_header("Basic abc"), None);
    assert_eq!(from_auth_header("Bearer lat_short_x"), None);
}

#[test]
fn revoked_token_fails_on_the_next_request() {
    let r = rig();
    let m = r.mint(&[Scope::ContentView]);
    r.verify(&m.token, Scope::ContentView).unwrap();
    let got = r.ag.revoke(&r.store, &r.audit, r.editor, m.id);
    assert!(matches!(got, Err(Error::Forbidden(_))), "{got:?}");
    r.verify(&m.token, Scope::ContentView).unwrap();
    r.ag.revoke(&r.store, &r.audit, r.usermgr, m.id).unwrap();
    let got = r.verify(&m.token, Scope::ContentView);
    assert!(matches!(got, Err(Error::Revoked)), "{got:?}");
    r.ag.revoke(&r.store, &r.audit, r.admin, m.id).unwrap();
    let revokes = r
        .events()
        .into_iter()
        .filter(|e| matches!(e, Event::Revoked { .. }));
    assert_eq!(revokes.count(), 1, "revoke is idempotent");
    let got =
        r.ag.revoke(&r.store, &r.audit, r.admin, lilith_store::Ulid::new());
    assert!(matches!(got, Err(Error::UnknownToken)), "{got:?}");
}

#[test]
fn expired_token_fails() {
    let r = rig();
    let m = r.mint(&[Scope::ContentView]);
    r.clock.advance(DAY - 1);
    r.verify(&m.token, Scope::ContentView).unwrap();
    r.clock.advance(1);
    let got = r.verify(&m.token, Scope::ContentView);
    assert!(matches!(got, Err(Error::Expired)), "{got:?}");
}

#[test]
fn wrong_prefix_or_secret_fail_alike_and_write_nothing() {
    let r = rig();
    let m = r.mint(&[Scope::ContentView]);
    let (head, secret) = m.token.rsplit_once('_').unwrap();
    let flip = |s: &str| {
        s.chars()
            .map(|c| if c == '0' { '1' } else { '0' })
            .collect::<String>()
    };
    let bad_secret = format!("{head}_{}", flip(secret));
    let bad_prefix = format!("{TAG}{}_{secret}", flip(&m.prefix));
    for t in [
        bad_secret.as_str(),
        &bad_prefix,
        "",
        "lat_",
        &m.token[..m.token.len() - 1],
    ] {
        let got = r.verify(t, Scope::ContentView);
        assert!(matches!(got, Err(Error::Invalid)), "{t:?}: {got:?}");
    }
    assert_eq!(r.count(LAST_USED), 0);
    assert_eq!(used(&r), 0);
}

#[test]
fn demoted_minter_takes_the_tokens_rights_with_them() {
    let r = rig();
    let m = r.mint(&[Scope::ContentView, Scope::AuditView]);
    r.verify(&m.token, Scope::AuditView).unwrap();
    rbac::in_tx(&r.store, |c| {
        rbac::set_role(c, &NoAudit, r.owner, r.admin, "editor")
    })
    .unwrap();
    let got = r.verify(&m.token, Scope::AuditView);
    assert!(matches!(got, Err(Error::Forbidden(_))), "{got:?}");
    r.verify(&m.token, Scope::ContentView).unwrap();
    rbac::in_tx(&r.store, |c| {
        rbac::remove_user(c, &NoAudit, r.owner, r.admin)
    })
    .unwrap();
    let got = r.verify(&m.token, Scope::ContentView);
    assert!(
        matches!(got, Err(Error::Forbidden(_))),
        "removed minter: {got:?}"
    );
}

#[test]
fn use_is_audited_once_per_minute_and_last_used_always_moves() {
    let r = rig();
    let m = r.mint(&[Scope::ContentView]);
    for _ in 0..3 {
        r.clock.advance(1000);
        r.verify(&m.token, Scope::ContentView).unwrap();
    }
    assert_eq!(used(&r), 1);
    assert_eq!(r.count(LAST_USED), r.clock.now_ms());
    r.clock.advance(MIN);
    r.verify(&m.token, Scope::ContentView).unwrap();
    assert_eq!(used(&r), 2);
    let want = Event::Used {
        id: m.id,
        scope: Scope::ContentView,
    };
    assert_eq!(r.events().last(), Some(&want));
}

#[test]
fn token_never_stored_or_audited_in_plaintext() {
    let r = rig();
    let m = r.mint(&[Scope::ContentView, Scope::SupportView]);
    r.verify(&m.token, Scope::SupportView).unwrap();
    r.ag.revoke(&r.store, &r.audit, r.admin, m.id).unwrap();
    let secret = m.token.rsplit_once('_').unwrap().1.to_string();
    let mut dump = Vec::new();
    for entry in std::fs::read_dir(r.dir.path()).unwrap() {
        dump.extend(std::fs::read(entry.unwrap().path()).unwrap());
    }
    let dump = String::from_utf8_lossy(&dump);
    assert!(dump.contains(&m.prefix), "the dump really holds the table");
    assert!(!dump.contains(&secret) && !dump.contains(&m.token));
    let audit = format!("{:?}", r.events());
    assert!(!audit.contains(&secret), "audit never holds the secret");
}
