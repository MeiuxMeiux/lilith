//! Tests for the security headers (split from headers.rs at its line cap).
use super::{apply, FrameAncestors, FrameSrc, ScriptEval, CSP, IMG_DATA, SCRIPT_EVAL};
use axum::http::header;
use axum::response::{IntoResponse, Response};

fn directive(name: &str) -> &'static str {
    CSP.split(';')
        .map(str::trim)
        .find(|d| d.split_whitespace().next() == Some(name))
        .unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn only_img_src_allows_blob() {
    assert_eq!(directive("img-src"), "img-src 'self' blob:");
    for d in CSP.split(';').map(str::trim) {
        if !d.starts_with("img-src") {
            assert!(!d.contains("blob:") && !d.contains("data:"), "{d}");
        }
    }
    assert_eq!(directive("script-src"), "script-src 'self'");
    assert_eq!(directive("default-src"), "default-src 'self'");
}

#[test]
fn frame_override_takes_self_or_https_hosts_only() {
    let f = FrameAncestors::new(&["'self'", "https://nocturne.example:8443"]).unwrap();
    let csp = f.csp();
    assert!(csp.contains("frame-ancestors 'self' https://nocturne.example:8443;"));
    assert_eq!(csp.replace(&f.0, "'none'"), CSP);
    let bad = [
        "*",
        "http://x.example",
        "https://a b",
        "'none'; script-src *",
        "data:",
    ];
    for b in bad {
        assert_eq!(FrameAncestors::new(&[b]), None, "{b}");
    }
    assert_eq!(FrameAncestors::new::<&str>(&[]), None);
}

fn csp_of(res: &Response) -> String {
    res.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn script_eval_widens_script_src_on_that_response_only() {
    let plain = apply("x".into_response()).await;
    assert_eq!(csp_of(&plain), CSP);
    let mut r = "x".into_response();
    r.extensions_mut().insert(ScriptEval);
    let r = apply(r).await;
    let csp = csp_of(&r);
    assert!(csp.contains(&format!("{SCRIPT_EVAL};")), "{csp}");
    assert!(csp.contains(&format!("{IMG_DATA};")), "{csp}");
    let back = csp.replace(SCRIPT_EVAL, "script-src 'self'");
    assert_eq!(back.replace(IMG_DATA, "img-src 'self' blob:"), CSP);
    assert!(!csp.contains("unsafe-inline"));
    assert!(r.headers().contains_key(header::X_FRAME_OPTIONS));
    // Both loosenings on one response.
    let mut r = "x".into_response();
    r.extensions_mut().insert(ScriptEval);
    r.extensions_mut()
        .insert(FrameAncestors::new(&["'self'"]).unwrap());
    let csp = csp_of(&apply(r).await);
    assert!(
        csp.contains("frame-ancestors 'self';") && csp.contains(SCRIPT_EVAL),
        "{csp}"
    );
}

#[tokio::test]
async fn frame_src_lists_only_the_given_https_origins() {
    for bad in [
        "'self'",
        "*",
        "http://w.nocturne.test",
        "https://a b",
        "x; script-src *",
    ] {
        assert_eq!(FrameSrc::new(&[bad]), None, "{bad}");
    }
    assert_eq!(FrameSrc::new::<&str>(&[]), None);
    let f = FrameSrc::new(&["https://w.player.test", "https://v.player.test"]).unwrap();
    let mut r = "x".into_response();
    r.extensions_mut().insert(f);
    let r = apply(r).await;
    let csp = csp_of(&r);
    let want =
        "frame-src 'self' https://w.player.test https://v.player.test; frame-ancestors 'none'";
    assert!(csp.contains(want), "{csp}");
    let back = csp.replace(
        "frame-src 'self' https://w.player.test https://v.player.test; ",
        "",
    );
    assert_eq!(back, CSP);
    assert!(r.headers().contains_key(header::X_FRAME_OPTIONS));
}

#[tokio::test]
async fn script_src_adds_only_the_given_https_origins() {
    use super::ScriptSrc;
    for bad in [
        "http://w.player.test",
        "'self'",
        "'unsafe-inline'",
        "https://a b",
        "*",
    ] {
        assert_eq!(ScriptSrc::new(&[bad]), None, "{bad}");
    }
    let mut res = "x".into_response();
    res.extensions_mut()
        .insert(ScriptSrc::new(&["https://w.player.test"]).unwrap());
    let csp = csp_of(&apply(res).await);
    assert!(
        csp.contains("script-src 'self' https://w.player.test;"),
        "{csp}"
    );
    assert!(
        !csp.contains("unsafe") && !csp.contains("frame-src"),
        "{csp}"
    );
    let plain = csp_of(&apply("x".into_response()).await);
    assert!(plain.contains("script-src 'self';"), "{plain}");
}
