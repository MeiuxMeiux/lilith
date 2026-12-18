//! W4-07c: Echo in the real app at /p/echo. Disabled = 404; minting a share needs a
//! session (401), CSRF and live `echo.share` (403, a member never holds it), answers 201
//! no-store; the token 303s no-store; revoke is 204; disabling is inert and keeps rows.
//! The site's OG card serves as a PNG; `/qr` encodes same-site targets only.

use crate::rig;

use lilith_auth::rbac;
use lilith_skin::render::{OgImage, Page};
use lilithd::audit::ChainHook;
use rig::{parse, rig, Rig};

fn shares(r: &Rig) -> i64 {
    let q = "SELECT COUNT(*) FROM echo_shares";
    let st = &r.booted.state.store;
    st.read(|c| Ok(c.one::<(i64,)>(q, [])?.0)).unwrap()
}

fn hv<'a>(res: &'a axum::http::Response<axum::body::Body>, k: &str) -> &'a str {
    res.headers()
        .get(k)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

#[tokio::test]
async fn shares_gate_redirect_revoke_and_disable_keeps_rows() {
    let r = rig();
    let owner = r.owner();
    let body = r#"{"target":"/notes/first","ttl_secs":60}"#;
    let post = |w, csrf| r.call("POST", "/p/echo/shares", w, csrf, Some(body));
    assert_eq!(post(Some(&owner), true).await.0, 404, "disabled");
    r.booted.state.plugins.enable("echo").unwrap();

    assert_eq!(post(None, false).await.0, 401, "no session");
    let (code, res, _) = post(Some(&owner), false).await;
    assert_eq!(
        (code, hv(&res, "cache-control")),
        (403, "no-store"),
        "no CSRF"
    );
    let st = &r.booted.state;
    let member = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, "Nocturne Member", "member")
    })
    .unwrap();
    let member = r.who(member);
    assert_eq!(
        post(Some(&member), true).await.0,
        403,
        "member lacks echo.share"
    );

    let (code, res, text) = post(Some(&owner), true).await;
    assert_eq!(
        (code, hv(&res, "cache-control")),
        (201, "no-store"),
        "{text}"
    );
    let v = parse(&text);
    let (tok, id) = (v["token"].as_str().unwrap(), v["id"].as_str().unwrap());
    assert_eq!(v["url"], format!("http://localhost/p/echo/s/{tok}"));

    let link = format!("/p/echo/s/{tok}");
    let (code, res, _) = r.call("GET", &link, None, false, None).await;
    let got = (code, hv(&res, "location"), hv(&res, "cache-control"));
    assert_eq!(got, (303, "/notes/first", "no-store"));

    let del = format!("/p/echo/shares/{id}");
    assert_eq!(
        r.call("DELETE", &del, Some(&member), true, None).await.0,
        403
    );
    let (code, res, _) = r.call("DELETE", &del, Some(&owner), true, None).await;
    assert_eq!((code, hv(&res, "cache-control")), (204, "no-store"));
    assert_eq!(r.call("GET", &link, None, false, None).await.0, 404);

    let kept = shares(&r);
    assert_eq!(kept, 1);
    r.booted.state.plugins.disable("echo").unwrap();
    assert_eq!(post(Some(&owner), true).await.0, 404, "inert");
    assert_eq!(r.call("GET", &link, None, false, None).await.0, 404);
    assert_eq!(shares(&r), kept, "disable never deletes");
}

#[tokio::test]
async fn og_card_serves_png_and_qr_is_same_site_only() {
    let r = rig();
    r.booted.state.plugins.enable("echo").unwrap();
    let page = Page {
        path: "/notes/moonrise".into(),
        title: "Moonrise".into(),
        description: "Harbour notes".into(),
        ..Page::default()
    };
    let og = lilithd::wire::echo::og("Nocturne", &r.booted.state.store);
    let url = og.og_image(&page).expect("echo enabled: a card URL");
    assert!(
        url.starts_with("/p/echo/og/") && url.ends_with(".png"),
        "{url}"
    );
    let (code, res, _) = r.call("GET", &url, None, false, None).await;
    assert_eq!((code, hv(&res, "content-type")), (200, "image/png"));

    let (code, res, svg) = r
        .call("GET", "/p/echo/qr?u=%2Fnotes%2Ffirst", None, false, None)
        .await;
    assert_eq!((code, hv(&res, "content-type")), (200, "image/svg+xml"));
    assert_eq!(
        svg,
        lilith_echo::qr_svg("http://localhost/notes/first").unwrap()
    );
    let long = format!("/p/echo/qr?u=%2F{}", "a".repeat(600));
    for bad in [
        "/p/echo/qr?u=https%3A%2F%2Fx.example",
        "/p/echo/qr?u=http%3A%2F%2Flocalhost%2Fa",
        "/p/echo/qr?u=%2F%2Fx.example",
        "/p/echo/qr?u=javascript%3Aalert(1)",
        "/p/echo/qr?u=data%3Atext%2Fhtml%2Cx",
        long.as_str(),
    ] {
        assert_eq!(r.call("GET", bad, None, false, None).await.0, 400, "{bad}");
    }
}
