//! W3-03b: the public auth pages (/admin/link, /admin/add-device, /admin/recover) serve
//! the same shell page as /admin: same CSP, no inline script or style, no session made.

use crate::rig;

use rig::rig;

#[tokio::test]
async fn public_auth_pages_serve_the_shell_with_the_same_headers() {
    let r = rig();
    let (_, base, admin) = r.call("GET", "/admin", None, false, None).await;
    let csp = base.headers()["content-security-policy"].clone();
    for path in lilithd::ui::PAGES {
        let (code, res, html) = r.call("GET", path, None, false, None).await;
        assert_eq!(code, 200, "{path}");
        assert_eq!(html, admin, "{path}: one page, the shell picks its mode");
        assert_eq!(res.headers()["content-security-policy"], csp, "{path}");
        assert_eq!(res.headers()["cache-control"], "no-store", "{path}");
        assert!(
            res.headers().get("set-cookie").is_none(),
            "{path}: no session"
        );
        assert!(html.contains("<li-admin-shell>"));
        assert!(!html.contains("<script>") && !html.contains("style="));
        assert!(!html.contains("csrf-token"), "{path}: no session, no token");
    }
}

#[tokio::test]
async fn a_signed_in_browser_gets_its_csrf_on_the_recover_page() {
    let r = rig();
    let o = r.owner();
    let (code, _, html) = r.call("GET", "/admin/recover", Some(&o), false, None).await;
    assert_eq!(code, 200);
    assert!(html.contains(&format!("content=\"{}\"", o.issued.csrf)));
}
