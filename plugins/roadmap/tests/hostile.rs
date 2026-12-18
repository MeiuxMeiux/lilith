//! Hostile card files: traversal names, symlinks, oversize, bad UTF-8, `<script>`
//! titles and tags. Refused, or escaped by the skin on every HTML path.

use crate::common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use lilith_plugin_roadmap::card::{parse, MAX_BYTES};
use lilith_plugin_roadmap::{load_dir, Refusal};
use tower::ServiceExt;

#[test]
fn bad_names_and_sizes_refused() {
    let ok = b"# NOC-9 Fine\n";
    for name in [
        "../NOC-9.md",
        "a/NOC-9.md",
        "..md",
        "-x.md",
        "NOC 9.md",
        "NOC-9.txt",
        ".md",
    ] {
        assert_eq!(parse(name, ok), Err(Refusal::BadName), "{name}");
    }
    let big = vec![b'a'; MAX_BYTES + 1];
    assert_eq!(parse("NOC-9.md", &big), Err(Refusal::TooBig));
    assert_eq!(parse("NOC-9.md", b"# NOC-9 \xff"), Err(Refusal::NotUtf8));
    assert_eq!(
        parse("NOC-9.md", b"# NOC-8 Other"),
        Err(Refusal::IdMismatch)
    );
    assert_eq!(parse("NOC-9.md", b"no heading"), Err(Refusal::NoHeading));
    let long = format!("# NOC-9 {}", "x".repeat(201));
    assert_eq!(parse("NOC-9.md", long.as_bytes()), Err(Refusal::BadTitle));
    assert_eq!(parse("NOC-9.md", b"# NOC-9 a\x07b"), Err(Refusal::BadTitle));
    assert!(matches!(
        parse("NOC-9.md", b"# NOC-9 a\nStatus: soon"),
        Err(Refusal::BadStatus(_))
    ));
    assert!(matches!(
        parse("NOC-9.md", b"# NOC-9 a\nTags: <b>"),
        Err(Refusal::BadTag(_))
    ));
    assert!(
        !parse("NOC-9.md", b"# NOC-9 a\nVisibility: publicish")
            .unwrap()
            .public
    );
}

#[test]
fn loader_skips_links_dirs_and_oversize() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    std::fs::write(p.join("NOC-1.md"), "# NOC-1 Good\nVisibility: public").unwrap();
    std::fs::write(p.join("NOC-2.md"), vec![b'a'; MAX_BYTES + 10]).unwrap();
    std::fs::write(p.join("bad name.md"), "# x y").unwrap();
    std::fs::write(p.join("notes.txt"), "ignored").unwrap();
    std::fs::create_dir(p.join("NOC-3.md")).unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("NOC-4.md"), "# NOC-4 Outside").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path().join("NOC-4.md"), p.join("NOC-4.md")).unwrap();
    let (cards, skipped) = load_dir(p).unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].id, "NOC-1");
    let names: Vec<_> = skipped.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"NOC-2.md") && names.contains(&"bad name.md"));
    assert!(names.contains(&"NOC-3.md"));
    #[cfg(unix)]
    assert!(names.contains(&"NOC-4.md"), "symlink refused");
}

#[test]
fn script_titles_escaped_everywhere() {
    let (b, _) = common::board("roadmap-hostile-xss");
    let evil = "<script>alert(1)</script> & \"q\"";
    let card = parse(
        "NOC-5.md",
        format!("# NOC-5 {evil}\nVisibility: public\nTags: x").as_bytes(),
    );
    b.sync_cards(&[card.unwrap()]).unwrap();
    for html in [
        b.page().unwrap(),
        b.tag_page("x").unwrap(),
        b.tag_page("<img>").unwrap(),
    ] {
        assert!(
            !html.contains("<script>") && !html.contains("<img>"),
            "{html}"
        );
        assert!(html.contains("Roadmap"));
    }
    assert!(b
        .page()
        .unwrap()
        .contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp;"));
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    for path in [
        "/",
        "/tags/x",
        "/tags/%3Cscript%3E",
        "/search?q=%3Cscript%3E",
    ] {
        let req = Request::get(path).body(Body::empty()).unwrap();
        let res = rt.block_on(lilith_plugin_roadmap::routes::router(b.clone()).oneshot(req));
        let res = res.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{path}");
        let kind = res.headers()["content-type"].to_str().unwrap().to_owned();
        let body = rt
            .block_on(axum::body::to_bytes(res.into_body(), 1 << 20))
            .unwrap();
        let s = String::from_utf8_lossy(&body);
        if path.starts_with("/search") {
            assert_eq!(kind, "application/json", "never served as HTML");
            serde_json::from_str::<serde_json::Value>(&s).unwrap();
        } else {
            assert!(!s.contains("<script>"), "{path}: {s}");
        }
    }
}

#[test]
fn search_route_is_rate_limited() {
    let (b, clock) = common::board("roadmap-hostile-rate");
    let c = clock.clone();
    let lim = lilith_plugin_roadmap::Limiter::new(2, 60_000, std::sync::Arc::new(move || c.now()));
    let b = b.with_search_limiter(lim);
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let hit = |b: &lilith_plugin_roadmap::Board| {
        let req = Request::get("/search?q=x").body(Body::empty()).unwrap();
        rt.block_on(lilith_plugin_roadmap::routes::router(b.clone()).oneshot(req))
            .unwrap()
            .status()
    };
    assert_eq!(hit(&b), StatusCode::OK);
    assert_eq!(hit(&b), StatusCode::OK);
    assert_eq!(hit(&b), StatusCode::TOO_MANY_REQUESTS);
}
