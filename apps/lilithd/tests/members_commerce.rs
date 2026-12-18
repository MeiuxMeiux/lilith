//! W5-08 x W5-04c: lilithd now migrates member_profiles, so a signed-up member who posts
//! no email at checkout gets their profile email frozen on the order (`source = profile`);
//! a member without a profile row still gets 422 `email.required`.
#![cfg(feature = "commerce")]

mod commerce_kit;
use crate::rig;

use commerce_kit::{count, member, order_body, rig, seed};
use lilith_auth::members::SignUp;
use lilith_auth::webauthn::softkey::SoftKey;
use lilithd::wire::members::{service, Hook};
use rig::parse;
use serde_json::json;

const PROFILE_EMAIL: &str = "lune@nocturne.example";

#[tokio::test]
async fn member_checkout_falls_back_to_the_profile_email() {
    let r = rig();
    let owner = r.owner();
    let (_, v) = seed(&r, &owner, 1200, 3).await;
    let st = &r.booted.state;
    let m = service(st);
    m.set_signups(&st.store, &Hook, owner.user, true).unwrap();
    let form = SignUp {
        handle: "lune".into(),
        display_name: "Nocturne Lune".into(),
        email: Some(PROFILE_EMAIL.into()),
    };
    let (ch, ccr) = m.start_signup(&st.store, &Hook, &form).unwrap();
    let mut key = SoftKey::new("lune", &st.origin);
    let cred = key.register(&ccr);
    let (user, _) = m
        .finish_signup(&st.store, &Hook, ch, &cred, "Laptop")
        .unwrap();
    let lune = r.who(user);
    let bare = member(&r, &owner, "Nocturne Bo", "member");

    let url = "/p/commerce/checkout";
    let cart = json!({ "variant": v, "qty": 1 }).to_string();
    for w in [&lune, &bare] {
        let c = r.call("POST", "/p/commerce/cart", Some(w), true, Some(&cart));
        assert_eq!(c.await.0, 200);
    }
    let no_email = || async {
        let mut b = order_body(&r, None).await;
        b.as_object_mut().unwrap().remove("email");
        b.to_string()
    };
    let b = no_email().await;
    let (code, _, text) = r.call("POST", url, Some(&bare), true, Some(&b)).await;
    let want = (422, r#"{"error":"email.required"}"#);
    assert_eq!((code, text.as_str()), want, "no profile row, no fallback");

    let b = no_email().await;
    let (code, _, text) = r.call("POST", url, Some(&lune), true, Some(&b)).await;
    assert_eq!(code, 200, "{text}");
    let order = parse(&text)["order"].as_str().unwrap().to_owned();
    let q = format!(
        "SELECT COUNT(*) FROM commerce_order_emails WHERE order_id = '{order}'
         AND email = '{PROFILE_EMAIL}' AND source = 'profile'"
    );
    assert_eq!(count(&r, &q), 1, "profile email frozen on the order");
}
