//! NIGHT-LILITH-07: with content on, live funnel steps wear the site chrome (header, nav,
//! footer, skin sheet) like the mail subscribe page (OH-08c); a visitor never leaves the
//! site's frame mid-journey. The step itself stays script-free and the capture form keeps
//! its guard fields; the plugin's cookie and `no-store` stand.
#![cfg(all(feature = "funnels", feature = "mail"))]

#[allow(dead_code)] // shared kit: this test uses part of it
mod funnels_kit;

use funnels_kit::{hidden, req, site};

#[tokio::test]
async fn every_step_wears_the_site_frame() {
    let (r, _, _) = site();
    r.booted.state.plugins.enable("content").unwrap();
    let steps = [
        ("/p/funnels/launch", "<h1>Meet Nocturne</h1>"),
        ("/p/funnels/launch/1", "li-funnel-form"),
        ("/p/funnels/launch/2", "<h1>Thank you</h1>"),
    ];
    for (url, mark) in steps {
        let (code, res, html) = r.send(req("GET", url, &[], "")).await;
        assert_eq!(code, 200, "{url}");
        let framed = html.contains("<header") && html.contains("li-site-footer");
        assert!(framed && html.contains(mark), "{url}: {html}");
        assert_eq!(html.matches("<main").count(), 1, "{url}: one main");
        assert!(!html.contains("<script>"), "{url}: no inline script");
        assert_eq!(res.headers()["cache-control"], "no-store", "{url}");
        if url.ends_with("/1") {
            assert!(hidden(&html).iter().any(|(k, _)| k == "_n"), "guard fields");
        }
    }
    let (_, res, _) = r.send(req("GET", "/p/funnels/launch", &[], "")).await;
    assert!(
        res.headers().contains_key("set-cookie"),
        "first-party cookie kept"
    );
    let (code, _, html) = r.send(req("GET", "/p/funnels/nope", &[], "")).await;
    assert!(
        code == 404 && !html.contains("<header"),
        "a miss is not dressed"
    );
}
