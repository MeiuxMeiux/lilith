//! W5-01b admin book routes on the live app: 401 without a session, 403 for an editor
//! (no `pricing.edit`) and without CSRF; a bad book is 422 with its typed code and no
//! row; revisions append and each PUT lands on the kernel audit chain.
#![cfg(feature = "pricing")]

use crate::rig;

use rig::{parse, rig, Rig};
use serde_json::json;

const URL: &str = "/p/pricing/admin/book";

fn count(r: &Rig, q: &str) -> i64 {
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
}

fn doc(theme_cents: i64) -> String {
    json!({
        "book": { "version": 1, "items": [
            { "sku": "NOC-APP", "name": "Nocturne desktop licence", "unit_cents": 4900, "category": "software" },
            { "sku": "NOC-THEME", "name": "Nocturne theme pack", "unit_cents": theme_cents, "category": "content" }
        ] }
    })
    .to_string()
}

#[tokio::test]
async fn admin_gate_typed_422_and_audited_revisions() {
    let r = rig();
    let owner = r.owner();
    let editor = r.editor(&owner);
    r.booted.state.plugins.enable("pricing").unwrap();
    let body = doc(900);

    assert_eq!(r.call("PUT", URL, None, true, Some(&body)).await.0, 401);
    assert_eq!(r.call("GET", URL, None, false, None).await.0, 401);
    assert_eq!(
        r.call("PUT", URL, Some(&editor), true, Some(&body)).await.0,
        403
    );
    let revs = format!("{URL}/revisions");
    assert_eq!(
        r.call("GET", &revs, Some(&editor), false, None).await.0,
        403
    );
    assert_eq!(
        r.call("PUT", URL, Some(&owner), false, Some(&body)).await.0,
        403,
        "CSRF"
    );

    let bad = doc(-5);
    let (code, _, text) = r.call("PUT", URL, Some(&owner), true, Some(&bad)).await;
    assert_eq!(
        (code, parse(&text)["error"].clone()),
        (422, json!("pricing.negative"))
    );
    assert_eq!(count(&r, "SELECT COUNT(*) FROM pricing_books"), 0, "no row");

    let audit = "SELECT COUNT(*) FROM audit_log WHERE action = 'pricing.book.put'";
    for (n, cents) in [(1, 900), (2, 950)] {
        let (code, _, text) = r
            .call("PUT", URL, Some(&owner), true, Some(&doc(cents)))
            .await;
        assert_eq!(code, 200, "{text}");
        assert_eq!(parse(&text)["revision"]["version"], json!(n));
    }
    assert_eq!(count(&r, "SELECT COUNT(*) FROM pricing_books"), 2);
    assert_eq!(count(&r, audit), 2);
    let (code, _, text) = r.call("GET", &revs, Some(&owner), false, None).await;
    let v = parse(&text);
    assert_eq!(code, 200);
    assert_eq!(v["revisions"][0]["version"], json!(2));
    assert_eq!(v["revisions"][0]["author"], json!(owner.user.to_string()));
    let (_, _, text) = r.call("GET", URL, Some(&owner), false, None).await;
    assert_eq!(
        parse(&text)["doc"]["book"]["items"][1]["unit_cents"],
        json!(950)
    );
}
