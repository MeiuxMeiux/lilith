//! W7-05h: every site page's footer links "Report a problem" to the no-JS report page
//! with `from=` its own path, only when tickets is compiled in AND enabled; disabling
//! it at runtime drops the link (the flag is in the page cache key); the report page
//! itself carries none. Without the feature there is never a link.
#![cfg(feature = "content")]

use crate::rig;
#[cfg(feature = "tickets")]
use crate::tickets_kit;

use std::path::Path;
use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Portable, RenderCfg};
use rig::Rig;

#[cfg(feature = "tickets")]
const LINK: &str = "class=\"li-report-link\" href=\"/p/tickets/new?from=";

async fn get(r: &Rig, path: &str) -> (u16, String) {
    let req = Request::get(path).header("accept", "text/html");
    let (code, _, text) = r.send(req.body(Body::empty()).unwrap()).await;
    (code, text)
}

/// Enable content and import the Nocturne fixture (six published pages).
async fn nocturne(r: &Rig, owner: &rig::Who) {
    let owner = r.step_up(owner);
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let folder = r.dir.path().join("import");
    assert_eq!(convert(&fixture, &folder).unwrap(), 6);
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let port = Portable::new(r.booted.state.store.clone(), clock, RenderCfg::default());
    assert_eq!(port.import(&folder).unwrap().added.len(), 6);
}

#[cfg(feature = "tickets")]
#[tokio::test]
async fn tickets_on_links_every_page_to_its_own_report() {
    let (r, owner) = tickets_kit::rig();
    nocturne(&r, &owner).await;
    let (code, home) = get(&r, "/").await;
    assert_eq!(code, 200);
    assert!(
        home.contains(&format!("{LINK}%2F\">Report a problem</a>")),
        "{home}"
    );
    let (_, pricing) = get(&r, "/pricing/").await;
    assert!(
        pricing.contains(&format!("{LINK}%2Fpricing\"")),
        "{pricing}"
    );
    let (_, again) = get(&r, "/").await; // cached: each path keeps its own from=
    assert!(again.contains(&format!("{LINK}%2F\"")) && !again.contains("%2Fpricing"));
    let (code, missing) = get(&r, "/no-such-page").await;
    assert_eq!(code, 404);
    assert!(missing.contains(LINK), "404 page links too");

    let (code, report) = get(&r, "/p/tickets/new?from=%2F").await;
    assert_eq!(code, 200, "{report}");
    assert!(report.contains("li-site-footer") && !report.contains("li-report-link"));

    r.booted.state.plugins.disable("tickets").unwrap();
    for p in ["/", "/pricing/"] {
        assert!(
            !get(&r, p).await.1.contains("li-report-link"),
            "{p}: off = no link"
        );
    }
    r.booted.state.plugins.enable("tickets").unwrap();
    assert!(get(&r, "/").await.1.contains(LINK), "back on");
}

#[cfg(not(feature = "tickets"))]
#[tokio::test]
async fn without_the_feature_there_is_no_link() {
    let r = rig::rig();
    let _ = r.booted.state.plugins.enable("tickets"); // not registered: refused
    nocturne(&r, &r.owner()).await;
    for p in ["/", "/pricing/", "/no-such-page"] {
        let (_, h) = get(&r, p).await;
        assert!(
            h.contains("li-site-footer") && !h.contains("li-report-link"),
            "{p}"
        );
    }
}
