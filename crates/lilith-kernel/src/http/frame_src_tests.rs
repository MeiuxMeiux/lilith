//! [`SiteSrc`]: the site-wide beacon loosening (https origins only, two directives only).
use super::SiteSrc;
use crate::http::tests::{get, opts};
use crate::http::{app, CSP};
use axum::http::header;
use axum::response::Response;

const BEACON: &str = "https://beacon.example";
const REPORT: &str = "https://report.example:8443";

fn csp(r: &Response) -> String {
    r.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_string()
}

#[test]
fn site_src_takes_https_origins_only() {
    let none: [&str; 0] = [];
    for bad in [
        "http://a.example",
        "'self'",
        "'unsafe-inline'",
        "*",
        "https://a b",
        "data:",
    ] {
        assert_eq!(SiteSrc::new(&[bad], &none), None, "{bad}");
        assert_eq!(SiteSrc::new(&none, &[bad]), None, "{bad}");
    }
    assert_eq!(SiteSrc::new(&none, &none), Some(SiteSrc::default()));
}

#[tokio::test]
async fn every_response_gains_exactly_the_beacon_origins() {
    let s = SiteSrc::new(&[BEACON], &[REPORT]).unwrap();
    for path in ["/healthz", "/no-such-page"] {
        let r = get(s.clone().layer(app(&opts())), path).await;
        let c = csp(&r);
        assert!(c.contains(&format!("script-src 'self' {BEACON};")), "{c}");
        assert!(c.contains(&format!("connect-src 'self' {REPORT};")), "{c}");
        let back = c
            .replace(&format!(" {BEACON}"), "")
            .replace(&format!(" {REPORT}"), "");
        assert_eq!(back, CSP, "nothing else moves");
    }
    let plain = get(SiteSrc::default().layer(app(&opts())), "/healthz").await;
    assert_eq!(csp(&plain), CSP);
}
