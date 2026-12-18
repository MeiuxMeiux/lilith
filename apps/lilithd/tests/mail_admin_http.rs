#![cfg(feature = "mail")]
//! W1-06: the mail admin API end to end over HTTP. Disabled = 404 (plugin gate);
//! enabled: signed out 401, owner reads the catalog the UI composes from (templates
//! compiled against the default skin), previews one, and a write without CSRF is 403.

use crate::rig;

use rig::{parse, rig};
use serde_json::{json, Map, Value};

#[tokio::test]
async fn mail_admin_over_http() {
    let r = rig();
    let (code, _, _) = r
        .call("GET", "/p/mail/admin/outbox", None, false, None)
        .await;
    assert_eq!(code, 404, "disabled plugin: no routes");
    r.booted.state.plugins.enable("mail").unwrap();
    let (code, _, _) = r
        .call("GET", "/p/mail/admin/outbox", None, false, None)
        .await;
    assert_eq!(code, 401, "signed out");

    let owner = r.owner();
    let (code, _, body) = r
        .call("GET", "/p/mail/admin/templates", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    let items = parse(&body)["items"].as_array().cloned().unwrap();
    assert!(!items.is_empty(), "built-in templates are wired");
    let t = &items[0];
    let vars: Map<String, Value> = t["schema"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (v["name"].as_str().unwrap().to_string(), v["sample"].clone()))
        .collect();
    let req = json!({ "template": t["id"], "vars": vars, "theme": "light" }).to_string();
    let (code, _, body) = r
        .call(
            "POST",
            "/p/mail/admin/preview",
            Some(&owner),
            true,
            Some(&req),
        )
        .await;
    assert_eq!(code, 200, "{body}");
    let p = parse(&body);
    assert_eq!(p["theme"], "light");
    assert!(p["html"].as_str().unwrap().contains("<html"), "{body}");

    let (code, _, body) = r
        .call(
            "GET",
            "/p/mail/admin/deliverability",
            Some(&owner),
            false,
            None,
        )
        .await;
    assert_eq!(code, 200, "{body}");
    let (code, _, body) = r
        .call(
            "POST",
            "/p/mail/admin/compose",
            Some(&owner),
            false,
            Some("{}"),
        )
        .await;
    assert_eq!((code, parse(&body)["error"].clone()), (403, json!("csrf")));
}
