//! Boot on a temp data dir: health, setup link once, UI assets, audit chain intact.

use crate::rig;

use axum::body::Body;
use axum::http::Request;
use rig::{reboot, rig, SHELL_JS};

#[tokio::test]
async fn empty_install_boots_healthy_and_prints_one_setup_link() {
    let r = rig();
    let link = r
        .booted
        .setup_link
        .clone()
        .expect("empty install gets a setup link");
    assert!(
        link.starts_with("http://localhost:8787/admin/setup#"),
        "{link}"
    );
    assert!(link.len() > "http://localhost:8787/admin/setup#".len() + 20);
    for path in ["/health", "/healthz"] {
        let (code, res, body) = r.call("GET", path, None, false, None).await;
        assert_eq!(code, 200, "{path}");
        assert_eq!(body, "ok");
        assert!(res.headers().contains_key("content-security-policy"));
    }
    let data = r.dir.path().join("data");
    for d in ["db", "logs", "backups", "media", "tmp"] {
        assert!(data.join(d).is_dir(), "{d}");
    }
    // The mint is audited; the chain verifies.
    let v = lilith_kernel::audit::verify(&r.booted.state.store).unwrap();
    assert!(
        matches!(v, lilith_kernel::audit::Verdict::Intact { rows: 1.., .. }),
        "{v:?}"
    );
}

#[tokio::test]
async fn a_finished_owner_means_no_link_on_the_next_boot() {
    let r = rig();
    assert!(r.booted.setup_link.is_some());
    let _owner = r.owner();
    let r2 = reboot(r.dir);
    assert!(
        r2.booted.setup_link.is_none(),
        "link printed once, not after setup"
    );
}

#[tokio::test]
async fn admin_page_loads_the_shell_under_a_hashed_name_only() {
    let r = rig();
    let (code, res, html) = r.call("GET", "/admin", None, false, None).await;
    assert_eq!(code, 200);
    assert!(res.headers()["content-type"]
        .to_str()
        .unwrap()
        .starts_with("text/html"));
    assert!(html.contains("<li-admin-shell>"));
    assert!(!html.contains("csrf-token"), "no session, no token");
    assert!(
        !html.contains("<script>") && !html.contains("style="),
        "no inline script/style"
    );
    let start = html.find("/admin/assets/").unwrap();
    let src = &html[start..html[start..].find('"').unwrap() + start];
    let name = src.trim_start_matches("/admin/assets/");
    let hash = name
        .trim_start_matches("li-admin-shell.")
        .trim_end_matches(".js");
    assert_eq!(hash.len(), 16, "{name}");
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    let (code, res, js) = r.call("GET", src, None, false, None).await;
    assert_eq!(code, 200);
    assert_eq!(js, SHELL_JS);
    assert!(res.headers()["cache-control"]
        .to_str()
        .unwrap()
        .contains("immutable"));
    let (code, _, _) = r
        .call("GET", "/admin/assets/li-admin-shell.js", None, false, None)
        .await;
    assert_eq!(code, 404, "unhashed name is not served");
}

#[tokio::test]
async fn signed_in_page_carries_the_csrf_meta() {
    let r = rig();
    let o = r.owner();
    let req = Request::get("/admin")
        .header("cookie", o.cookie())
        .body(Body::empty())
        .unwrap();
    let (code, _, html) = r.send(req).await;
    assert_eq!(code, 200);
    assert!(html.contains(&format!("content=\"{}\"", o.issued.csrf)));
}

#[tokio::test]
async fn unknown_paths_are_404_with_security_headers() {
    let r = rig();
    let (code, res, _) = r.call("GET", "/nope", None, false, None).await;
    assert_eq!(code, 404);
    assert!(res.headers().contains_key("content-security-policy"));
    assert!(res.headers().contains_key("x-request-id"));
}
