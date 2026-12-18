//! W6-06b: the Dantalion Listen page. Gated (401 signed out, 404 while Dantalion is off,
//! 403 without dantalion.view); its response alone has 'unsafe-eval' in script-src; the
//! tracks are same-origin files from <data>/media/audio with byte ranges; vendor/vizeiux is
//! served only for files its manifest lists.
#![cfg(feature = "dantalion")] // the routes mount always; enabling the plugin needs it compiled in

use crate::rig;

use std::path::Path;

use axum::body::Body;
use axum::http::Request;
use lilithd::wire::listen::PAGE;
use lilithd::wire::listen_files::audio_type;
use lilithd::wire::listen_media::range;
use rig::{rig, Rig};

fn csp(res: &axum::http::Response<Body>) -> String {
    res.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .into()
}

/// The rig's app rebuilt with the repo as the web root (vendor/vizeiux is committed).
fn with_web(r: &mut Rig) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let assets = lilithd::ui::Assets::load(&rig::opts(r.dir.path()).ui_dist).unwrap();
    r.app = lilithd::app_at(&r.booted, assets, Some(&root));
}

#[tokio::test(flavor = "multi_thread")]
async fn listen_page_is_gated_and_alone_allows_eval() {
    let mut r = rig();
    with_web(&mut r);
    let owner = r.owner();
    let editor = r.editor(&owner);
    assert_eq!(r.call("GET", PAGE, None, false, None).await.0, 401);
    assert_eq!(r.call("GET", PAGE, Some(&owner), false, None).await.0, 404);
    r.booted.state.plugins.enable("dantalion").unwrap();
    assert_eq!(r.call("GET", PAGE, Some(&editor), false, None).await.0, 403);

    let audio = r.dir.path().join("data/media/audio");
    std::fs::create_dir_all(&audio).unwrap();
    std::fs::write(audio.join("night-tone.wav"), b"RIFF0123456789").unwrap();
    std::fs::write(audio.join(".hidden.wav"), b"x").unwrap();
    std::fs::write(audio.join("notes.txt"), b"x").unwrap();
    let (code, res, html) = r.call("GET", PAGE, Some(&owner), false, None).await;
    assert_eq!(code, 200, "{html}");
    assert!(
        csp(&res).contains("script-src 'self' 'unsafe-eval';"),
        "{}",
        csp(&res)
    );
    assert!(
        !html.contains("<style") && !html.contains("<script>"),
        "{html}"
    );
    assert!(html.contains("<li-player id=\"dl-player\""));
    assert!(html.contains("<li-viz for=\"dl-player\" src=\"/vendor/vizeiux/\""));
    assert!(html.contains("&quot;src&quot;:&quot;/dantalion/media/night-tone.wav&quot;"));
    assert!(!html.contains("hidden") && !html.contains("notes.txt"));

    // Every other page keeps the strict CSP.
    let (_, other, _) = r
        .call("GET", "/p/dantalion", Some(&owner), false, None)
        .await;
    assert!(
        csp(&other).contains("script-src 'self';"),
        "{}",
        csp(&other)
    );
    let (_, css, _) = r
        .call("GET", "/dantalion/listen.css", None, false, None)
        .await;
    assert!(!csp(&css).contains("unsafe-eval"));

    // Media: gated, whole file, one range, bad range, unsafe names.
    let m = "/dantalion/media/night-tone.wav";
    assert_eq!(r.call("GET", m, None, false, None).await.0, 401);
    let (code, res, body) = r.call("GET", m, Some(&owner), false, None).await;
    assert_eq!((code, body.as_str()), (200, "RIFF0123456789"));
    assert_eq!(res.headers()["content-type"], "audio/wav");
    let ranged = |v: &str| {
        Request::get(m)
            .header("cookie", owner.cookie())
            .header("range", v)
            .body(Body::empty())
            .unwrap()
    };
    let (code, res, body) = r.send(ranged("bytes=4-7")).await;
    assert_eq!((code, body.as_str()), (206, "0123"));
    assert_eq!(res.headers()["content-range"], "bytes 4-7/14");
    assert_eq!(r.send(ranged("bytes=99-")).await.0, 416);
    for bad in [
        "/dantalion/media/notes.txt",
        "/dantalion/media/..%2Flilith.toml",
    ] {
        assert_eq!(
            r.call("GET", bad, Some(&owner), false, None).await.0,
            404,
            "{bad}"
        );
    }

    // Vizeiux: manifest files only.
    let (code, res, _) = r
        .call("GET", "/vendor/vizeiux/vizeiux-lite.js", None, false, None)
        .await;
    assert_eq!(code, 200);
    assert!(res.headers()["content-type"]
        .to_str()
        .unwrap()
        .starts_with("text/javascript"));
    let ok = "/vendor/vizeiux/vendor/butterchurn.min.js";
    assert_eq!(r.call("GET", ok, None, false, None).await.0, 200);
    for bad in [
        "/vendor/vizeiux/MANIFEST.sha256",
        "/vendor/vizeiux/../vizeiux.lock",
        "/vendor/kit/li-kit.js",
    ] {
        assert_eq!(r.call("GET", bad, None, false, None).await.0, 404, "{bad}");
    }
}

#[test]
fn ranges_and_names() {
    assert_eq!(range("bytes=0-", 10), Some((0, 9)));
    assert_eq!(range("bytes=2-4", 10), Some((2, 4)));
    assert_eq!(range("bytes=2-99", 10), Some((2, 9)));
    assert_eq!(range("bytes=-3", 10), Some((7, 9)));
    assert_eq!(range("bytes=9-2", 10), None);
    assert_eq!(range("bytes=10-", 10), None);
    assert_eq!(range("items=0-1", 10), None);
    assert_eq!(range("bytes=0-", 0), None);
    assert_eq!(audio_type("a.MP3"), Some("audio/mpeg"));
    for bad in [".a.mp3", "a b.mp3", "a/b.mp3", "a.exe", "mp3"] {
        assert_eq!(audio_type(bad), None, "{bad}");
    }
}
