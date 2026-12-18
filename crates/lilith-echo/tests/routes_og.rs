//! Routes: OG card cache, embed framing extension, QR SVG.

use crate::common;

use common::{app, call, get, hv};
use lilith_echo::{CardInput, Palette};

#[tokio::test]
async fn og_png_renders_once_then_serves_cache_and_embed_frames() {
    let (app, cards, _) = app();
    let k = cards.register(CardInput {
        title: "Moonrise".into(),
        site: "Nocturne".into(),
        byline: "Harbour notes".into(),
        path: "/notes/moonrise".into(),
        palette: Palette::default(),
    });
    let (code, h, a, fa) = call(&app, get(&format!("/og/{k}.png"))).await;
    assert_eq!((code, hv(&h, "content-type")), (200, "image/png"));
    assert!(fa.is_none(), "only the embed route frames");
    let (_, _, b, _) = call(&app, get(&format!("/og/{k}.png"))).await;
    assert_eq!((a, cards.renders()), (b, 1));
    assert_eq!(call(&app, get("/og/ffff.png")).await.0, 404);
    let (code, _, html, fa) = call(&app, get(&format!("/embed/{k}"))).await;
    let html = String::from_utf8(html).unwrap();
    assert_eq!(code, 200);
    assert!(html.contains("href=\"https://nocturne.example/notes/moonrise\""));
    assert!(!html.contains("<script") && !html.contains("style="));
    assert!(fa
        .unwrap()
        .csp()
        .contains("frame-ancestors 'self' https://partner.example;"));
    assert_eq!(call(&app, get("/embed/nope")).await.0, 404);
}

#[tokio::test]
async fn qr_svg_for_same_site_paths_only() {
    let (app, _, _) = app();
    let (code, h, svg, _) = call(&app, get("/qr?u=%2Fnotes%2Ffirst")).await;
    assert_eq!((code, hv(&h, "content-type")), (200, "image/svg+xml"));
    let svg = String::from_utf8(svg).unwrap();
    assert_eq!(
        svg,
        lilith_echo::qr_svg("https://nocturne.example/notes/first").unwrap()
    );
    let own = "/qr?u=https%3A%2F%2Fnocturne.example%2Fnotes%2Ffirst";
    let (code, _, svg2, _) = call(&app, get(own)).await;
    assert_eq!((code, String::from_utf8(svg2).unwrap()), (200, svg));
    let long = format!("/qr?u=%2F{}", "a".repeat(600));
    for bad in [
        "/qr",
        "/qr?u=https%3A%2F%2Fx.example",
        "/qr?u=https%3A%2F%2Fnocturne.example.x.example%2Fa",
        "/qr?u=http%3A%2F%2Fnocturne.example%2Fa",
        "/qr?u=%2F%2Fx.example",
        "/qr?u=javascript%3Aalert(1)",
        "/qr?u=data%3Atext%2Fhtml%2Cx",
        long.as_str(),
    ] {
        assert_eq!(call(&app, get(bad)).await.0, 400, "{bad}");
    }
}
