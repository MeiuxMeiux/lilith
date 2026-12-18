//! M8-04b adapter end to end: lists flow with the vault-backed `seal:subscribers` sealer
//! (real temp vault through the plugin Ctx); nothing plaintext at rest.

use crate::common;

use common::{Fx, NOW};
use mail::lists::{Lists, Sealer, Source, Subscribed, VaultSealer};

const A: &str = "reader@nocturne.example";
const BASE: &str = "https://nocturne.example/p/mail";

#[test]
fn subscribe_confirm_select_with_vault_sealer() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    let s = VaultSealer::from_ctx(&ctx).unwrap();
    let l = Lists::new(&s);
    l.ensure_list(&ctx, "news", "Nocturne news", NOW).unwrap();
    let Subscribed::Pending { token, .. } = l
        .subscribe(&ctx, "news", A, (Source::Form, None), NOW)
        .unwrap()
    else {
        panic!("expected pending");
    };
    l.confirm(&ctx, &token, None, NOW).unwrap();
    let r = l.recipients(&ctx, "news", BASE).unwrap();
    assert_eq!(r.iter().map(|r| r.email.as_str()).collect::<Vec<_>>(), [A]);
    let q = "SELECT email_ct FROM mail_subscribers";
    let ct: Vec<(Vec<u8>,)> = fx.store.read(|c| c.all(q, [])).unwrap();
    assert!(
        !ct[0].0.windows(A.len()).any(|w| w == A.as_bytes()),
        "sealed at rest"
    );
    assert_eq!(s.mac("lookup", b"x"), s.mac("lookup", b"x"), "mac stable");
    assert_ne!(
        s.mac("lookup", b"x"),
        s.mac("token", b"x"),
        "domains separate"
    );
}

#[test]
fn a_foreign_blob_does_not_open() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    let s = VaultSealer::from_ctx(&ctx).unwrap();
    let other = common::MemSealer::new().seal(A.as_bytes()).unwrap();
    assert!(s.open(&other).is_err());
}
