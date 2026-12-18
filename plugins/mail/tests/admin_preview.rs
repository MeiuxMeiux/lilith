//! M8-05c template catalog + preview: Nocturne samples, escaping, 422 on missing vars,
//! same RBAC/CSRF as the other admin routes, and nothing is ever queued.

use crate::common;

use common::admin::{admin_of, outbox_count, run, user, ALL};
use common::{mailer, Fx, MemSealer};
use mail::admin::{Op, PERM_VIEW};
use serde_json::json;

#[test]
fn templates_list_ids_titles_and_variable_schema() {
    let (fx, s, m) = (Fx::new(), MemSealer::new(), mailer());
    let a = admin_of(&s).with_mailer(&m);
    let r = run(
        &fx,
        &a,
        &user(ALL, false),
        Op::Templates,
        false,
        json!(null),
    );
    assert_eq!(r.status, 200, "{:?}", r.body);
    let items = r.body["items"].as_array().unwrap();
    let w = items.iter().find(|t| t["id"] == "welcome").unwrap();
    assert_eq!(
        (w["name"].as_str(), w["title"].as_str()),
        (Some("welcome"), Some("Welcome"))
    );
    assert_eq!(w["vars"], json!(["name", "confirm_url"]));
    assert_eq!(
        w["schema"][0],
        json!({ "name": "name", "required": true, "sample": "Rowan" })
    );
    let rc = items.iter().find(|t| t["id"] == "receipt").unwrap();
    assert_eq!(rc["schema"][4]["required"], false, "note is optional");
}

#[test]
fn no_mailer_is_404_so_the_ui_falls_back_to_plain_text() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let r = run(
        &fx,
        &admin_of(&s),
        &user(ALL, false),
        Op::Templates,
        false,
        json!(null),
    );
    assert_eq!(r.status, 404);
}

#[test]
fn preview_renders_html_and_text_twin_with_the_script_escaped() {
    let (fx, s, m) = (Fx::new(), MemSealer::new(), mailer());
    let a = admin_of(&s).with_mailer(&m);
    let vars = json!({ "name": "<script>alert(1)</script>", "confirm_url": "https://nocturne.example/c/1" });
    let body = json!({ "template": "welcome", "vars": vars, "theme": "light" });
    let r = run(&fx, &a, &user(ALL, false), Op::Preview, true, body);
    assert_eq!(r.status, 200, "{:?}", r.body);
    let html = r.body["html"].as_str().unwrap();
    assert!(!html.contains("<script>"), "raw script in preview html");
    assert!(html.contains("&lt;script&gt;"), "escaped form present");
    assert!(
        r.body["text"]
            .as_str()
            .unwrap()
            .contains("Welcome, <script>"),
        "text twin is plain"
    );
    assert_eq!(
        r.body["subject"],
        "Welcome to Nocturne, <script>alert(1)</script>"
    );
    assert_eq!(r.body["theme"], "light");
    assert_eq!(outbox_count(&fx), 0, "preview never queues");
}

#[test]
fn missing_or_unknown_vars_are_422_with_the_var_name() {
    let (fx, s, m) = (Fx::new(), MemSealer::new(), mailer());
    let (a, g) = (admin_of(&s).with_mailer(&m), user(ALL, false));
    let body = json!({ "template": "welcome", "vars": { "name": "Rowan" } });
    let r = run(&fx, &a, &g, Op::Preview, true, body);
    assert_eq!(
        (r.status, &r.body["error"], &r.body["var"]),
        (422, &json!("missing_var"), &json!("confirm_url"))
    );
    let body = json!({ "template": "welcome", "vars": { "plan": "x" } });
    let r = run(&fx, &a, &g, Op::Preview, true, body);
    assert_eq!((r.status, &r.body["var"]), (422, &json!("plan")));
    let r = run(
        &fx,
        &a,
        &g,
        Op::Preview,
        true,
        json!({ "template": "nope" }),
    );
    assert_eq!(r.status, 404);
}

#[test]
fn preview_needs_csrf_and_mail_send() {
    let (fx, s, m) = (Fx::new(), MemSealer::new(), mailer());
    let a = admin_of(&s).with_mailer(&m);
    let body = json!({ "template": "receipt" });
    let r = run(&fx, &a, &user(ALL, false), Op::Preview, false, body.clone());
    assert_eq!((r.status, &r.body["error"]), (403, &json!("csrf")));
    let r = run(&fx, &a, &user(&[PERM_VIEW], false), Op::Preview, true, body);
    assert_eq!((r.status, &r.body["error"]), (403, &json!("permission")));
    let r = run(
        &fx,
        &a,
        &user(&[PERM_VIEW], false),
        Op::Templates,
        false,
        json!(null),
    );
    assert_eq!(r.status, 403);
}
