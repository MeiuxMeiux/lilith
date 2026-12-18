//! W3-05b: per-role admin visibility over the 12-plugin Nocturne fixture. Each role
//! sees exactly its panels (plus the personal Account panel), lands in its home space
//! and gets a rail only with more than one space; the server filters, live.

#[path = "fixtures/spaces/fx.rs"]
mod fx;
use crate::rig;
#[path = "fixtures/spaces/see.rs"]
mod see;

use fx::{world, SCOPED_PANEL};
use see::{everything, ids, nav, role, sees};

#[tokio::test]
async fn owner_sees_everything() {
    let w = world();
    sees(&w, &w.owner, everything(), "home", true).await;
}

#[tokio::test]
async fn admin_sees_everything() {
    let w = world();
    sees(&w, role(&w, "admin"), everything(), "home", true).await;
}

#[tokio::test]
async fn editor_sees_desk_news_brand_and_home() {
    let w = world();
    let want = ids(&[
        ("desk", &["drafts", "posts", "calendar", "assets"]),
        ("news", &["queue", "schedule", "wire", "corrections"]),
        ("brand", &["logos", "palettes", "voice", "guides"]),
        ("tools", &["overview", "whats-new"]),
    ]);
    sees(&w, role(&w, "editor"), want, "desk", true).await;
}

#[tokio::test]
async fn moderator_sees_moderation_and_home() {
    let w = world();
    let mut want = ids(&[
        ("mod", &["reports", "queue", "appeals"]),
        ("tools", &["overview", "whats-new"]),
    ]);
    want.insert("held".into()); // W3-06d: anansi.moderate, home space
    sees(&w, role(&w, "moderator"), want, "moderation", true).await;
}

#[tokio::test]
async fn support_sees_counter_help_and_home() {
    let w = world();
    let want = ids(&[
        ("counter", &["orders", "customers", "pos", "returns"]),
        ("help", &["tickets", "inbox", "sla", "kb"]),
        ("tools", &["overview", "whats-new"]),
    ]);
    sees(&w, role(&w, "support"), want, "support", true).await;
}

#[tokio::test]
async fn member_gets_no_spaces_and_a_403_page() {
    let w = world();
    let m = role(&w, "member");
    let (code, v) = nav(&w, m).await;
    assert_eq!((code, v["error"].as_str()), (403, Some("no_spaces")));
    let (code, _, body) = w.r.call("GET", "/admin", Some(m), false, None).await;
    assert_eq!(code, 403);
    assert!(
        body.contains("No admin access") && !body.contains("<script"),
        "{body}"
    );
}

#[tokio::test]
async fn custom_clerk_sees_finance_only_without_rail() {
    let w = world();
    let want = ids(&[("finance", &["ledger", "invoices", "tax", "reports"])]);
    sees(&w, role(&w, "clerk"), want, "finance", false).await;
}

#[tokio::test]
async fn scoped_moderator_sees_one_panel_and_sibling_url_is_403() {
    let w = world();
    let s = &w.scoped;
    sees(&w, s, ids(&[("mod", &["queue"])]), "moderation", false).await;
    let url = |p: &str| format!("/admin/api/panels/{p}");
    let (code, _, _) =
        w.r.call("GET", &url(SCOPED_PANEL), Some(s), false, None)
            .await;
    assert_eq!(code, 200);
    let (code, _, _) =
        w.r.call("GET", &url("nocturne-mod-reports"), Some(s), false, None)
            .await;
    assert_eq!(code, 403);
    let (code, _, _) =
        w.r.call("GET", &url("nocturne-nope"), Some(s), false, None)
            .await;
    assert_eq!(code, 404);
}

#[tokio::test]
async fn landing_re_pin_needs_csrf_and_sticks() {
    let w = world();
    let e = role(&w, "editor");
    let put = |csrf: bool, space: &'static str| {
        let body = format!("{{\"space\":\"{space}\"}}");
        let r = &w.r;
        async move {
            r.call("PUT", "/admin/api/nav/landing", Some(e), csrf, Some(&body))
                .await
                .0
        }
    };
    assert_eq!(put(false, "newsroom").await, 403, "no CSRF token");
    assert_eq!(nav(&w, e).await.1["landing"], "desk");
    assert_eq!(
        put(true, "finance").await,
        404,
        "a space the editor cannot see"
    );
    assert_eq!(put(true, "newsroom").await, 200);
    assert_eq!(nav(&w, e).await.1["landing"], "newsroom");
}

#[tokio::test]
async fn signed_out_admin_page_is_the_shell() {
    let w = world();
    let (code, _, body) = w.r.call("GET", "/admin", None, false, None).await;
    assert_eq!(code, 200);
    assert!(body.contains("li-admin-shell"), "{body}");
}
