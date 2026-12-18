//! C6-06 routes: feeds, sitemap, area feeds, tag pages, search JSON and its rate limit.

mod common;

use common::disc::{site, SECRETS};
use lilith_plugin_content::discover::Window;
use lilith_plugin_content::Content;
use lilith_sdk::Plugin;

async fn get(r: axum::Router, uri: &str) -> (u16, String) {
    use tower::ServiceExt;
    let req = axum::http::Request::get(uri)
        .body(axum::body::Body::empty())
        .unwrap();
    let res = r.oneshot(req).await.unwrap();
    let code = res.status().as_u16();
    let b = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (code, String::from_utf8(b.to_vec()).unwrap())
}

#[test]
fn routes_serve_feeds_search_tags_and_limit() {
    let s = site();
    s.disc.sync().unwrap();
    s.disc.tag(&s.first, "Dusk").unwrap();
    s.disc.tag(&s.draft, "dusk").unwrap();
    let clock = s.clock.clone();
    let d = s.disc.clone().with_window(Window::new(
        2,
        60_000,
        std::sync::Arc::new(move || clock.now()),
    ));
    let r = Content::new(s.tree.clone())
        .with_discover(d)
        .routes()
        .unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        for (uri, want) in [
            ("/rss.xml", "<rss"),
            ("/atom.xml", "<feed"),
            ("/feed.json", "jsonfeed"),
            ("/sitemap.xml", "<urlset"),
            ("/area/notes/rss.xml", "Nocturne - Notes"),
        ] {
            let (code, body) = get(r.clone(), uri).await;
            assert_eq!(code, 200, "{uri}");
            assert!(body.contains(want), "{uri}");
            assert!(SECRETS.iter().all(|w| !body.contains(w)), "{uri}");
        }
        assert_eq!(get(r.clone(), "/area/lab/rss.xml").await.0, 404);
        let (code, page) = get(r.clone(), "/tag/dusk").await;
        assert_eq!(code, 200);
        assert!(
            page.contains("First light") && !page.contains("Draft secret"),
            "{page}"
        );
        assert_eq!(get(r.clone(), "/tag/%3Cscript%3E").await.0, 400);
        let (code, hits) = get(r.clone(), "/search?q=night+market").await;
        assert_eq!(code, 200);
        assert!(
            hits.contains("https://nocturne.test/notes/first-light"),
            "{hits}"
        );
        assert_eq!(get(r.clone(), "/search?q=%22NEAR%28").await.0, 200);
        assert_eq!(get(r.clone(), "/search?q=x").await.0, 429);
    });
}
