//! W5-03c staff catalog and order routes: 401 signed out; 403 for members, support and
//! anyone without CSRF; editors manage the catalog but not orders; every write is
//! audited; a refused change leaves no audit row.

mod web_rig;

use serde_json::json;
use web_rig::common::tee;
use web_rig::{m, web, As, ADMIN, ALICE, EDITOR, SUPPORT};

fn product() -> serde_json::Value {
    json!({ "slug": "nocturne-cap", "title": "Nocturne Cap", "category": "apparel",
            "tax_group": "standard", "active": true })
}

#[tokio::test]
async fn admin_routes_refuse_members_support_and_missing_csrf() {
    let w = web();
    let (_, v) = tee(&w.lib, 1);
    let urls = [
        ("/admin/products".to_owned(), product()),
        (
            format!("/admin/variants/{v}/stock"),
            json!({ "receive": 3, "reason": "count" }),
        ),
    ];
    for (url, body) in &urls {
        let anon = w
            .call("POST", url, As::default(), Some(body.clone()))
            .await
            .0;
        assert_eq!(anon, 401, "{url}");
        for who in [ALICE, SUPPORT] {
            let code = w.call("POST", url, m(who), Some(body.clone())).await.0;
            assert_eq!(code, 403, "{who} {url}");
        }
        let bare = As {
            who: Some(ADMIN),
            ..As::default()
        };
        assert_eq!(
            w.call("POST", url, bare, Some(body.clone())).await.0,
            403,
            "no csrf"
        );
    }
    assert!(w.audits().is_empty());
    assert_eq!(w.lib.shop.level(v).unwrap().on_hand, 1, "nothing moved");
}

#[tokio::test]
async fn editor_edits_catalog_audited_but_not_orders() {
    let w = web();
    let (code, r, _) = w
        .call("POST", "/admin/products", m(EDITOR), Some(product()))
        .await;
    assert_eq!(code, 200, "{r}");
    let p = r["result"]["id"].as_str().unwrap().to_owned();
    let var = json!({ "sku": "NOC-CAP", "options": { "size": "one" }, "price_cents": 1800, "active": true });
    let url = format!("/admin/products/{p}/variants");
    let (code, r, _) = w.call("POST", &url, m(EDITOR), Some(var)).await;
    assert_eq!(code, 200, "{r}");
    let v = r["result"]["id"].as_str().unwrap().to_owned();
    let url = format!("/admin/variants/{v}/stock");
    let (code, _, _) = w
        .call(
            "POST",
            &url,
            m(EDITOR),
            Some(json!({ "receive": 4, "reason": "count" })),
        )
        .await;
    assert_eq!(code, 200);
    let bad = json!({ "adjust": -9, "reason": "loss" });
    assert_eq!(
        w.call("POST", &url, m(EDITOR), Some(bad)).await.0,
        409,
        "below zero"
    );
    let (_, c, _) = w.call("GET", "/catalog", As::default(), None).await;
    assert_eq!(c["products"][0]["variants"][0]["price_cents"], json!(1800));
    assert_eq!(
        w.audits(),
        [
            "commerce.product.add",
            "commerce.variant.add",
            "commerce.stock"
        ],
        "refused adjust left no audit row"
    );
    let act = format!("/admin/orders/{}/act", lilith_store::Ulid::new());
    let code = w
        .call("POST", &act, m(EDITOR), Some(json!({ "action": "cancel" })))
        .await
        .0;
    assert_eq!(code, 403, "orders need commerce.fulfil");
}
