//! W5-04c `POST /checkout` contact email: absent (a guest, or a member without a
//! profile email) is 422 `email.required`, malformed is 422 `email.invalid`; neither
//! echoes the input or reserves anything; a good one is frozen on the order.

mod web_rig;

use serde_json::{json, Value};
use web_rig::common::tee;
use web_rig::shop::{guest, guest_cart, order_body, BUYER_EMAIL};
use web_rig::{m, web, ALICE};

fn order_of(o: &Value) -> lilith_store::Ulid {
    o["order"].as_str().unwrap().parse().unwrap()
}

#[tokio::test]
async fn guest_needs_a_clean_email() {
    let w = web();
    let (_, v) = tee(&w.lib, 5);
    let cookie = guest_cart(&w, &v.to_string(), 1).await;
    let long = format!("{}@nocturne.example", "a".repeat(250));
    let bads = [
        (Value::Null, "email.required"),
        (json!(""), "email.required"),
        (json!("   "), "email.required"),
        (json!(7), "email.invalid"),
        (json!("<b>x</b>@nocturne.example"), "email.invalid"),
        (json!("a@b@nocturne.example"), "email.invalid"),
        (json!("a\n@nocturne.example"), "email.invalid"),
        (json!(long), "email.invalid"),
    ];
    for (bad, want) in bads {
        let mut b = order_body("pickup", None);
        b["email"] = bad.clone();
        let (code, e, _) = w.call("POST", "/checkout", guest(&cookie), Some(b)).await;
        assert_eq!((code, e), (422, json!({ "error": want })), "{bad}");
    }
    let mut b = order_body("pickup", None);
    b.as_object_mut().unwrap().remove("email");
    let (code, e, _) = w.call("POST", "/checkout", guest(&cookie), Some(b)).await;
    assert_eq!(
        (code, e),
        (422, json!({ "error": "email.required" })),
        "absent"
    );
    assert_eq!(w.lib.shop.level(v).unwrap().reserved, 0, "nothing reserved");

    let mut b = order_body("pickup", None);
    b["email"] = json!(format!(" {BUYER_EMAIL} "));
    let (code, o, _) = w.call("POST", "/checkout", guest(&cookie), Some(b)).await;
    assert_eq!(code, 200, "{o}");
    let got = w.lib.shop.order_email(order_of(&o)).unwrap();
    assert_eq!(got.as_deref(), Some(BUYER_EMAIL));
}

#[tokio::test]
async fn member_without_profile_email_must_post_one() {
    let w = web();
    let (_, v) = tee(&w.lib, 5);
    let add = json!({ "variant": v.to_string(), "qty": 1 });
    let (code, _, _) = w.call("POST", "/cart", m(ALICE), Some(add)).await;
    assert_eq!(code, 200);
    let mut b = order_body("pickup", None);
    b["email"] = json!("");
    let (code, e, _) = w.call("POST", "/checkout", m(ALICE), Some(b)).await;
    let want = json!({ "error": "email.required" });
    assert_eq!(
        (code, e),
        (422, want),
        "no member_profiles table in the bare rig"
    );
    let (code, o, _) = w
        .call(
            "POST",
            "/checkout",
            m(ALICE),
            Some(order_body("pickup", None)),
        )
        .await;
    assert_eq!(code, 200, "{o}");
    let got = w.lib.shop.order_email(order_of(&o)).unwrap();
    assert_eq!(got.as_deref(), Some(BUYER_EMAIL));
}
