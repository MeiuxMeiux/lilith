//! N7-03 poll rendering: skin blocks escape question and options by construction.
mod common;

use common::moderation::MO;
use common::polls::{prig, spec};
use lilith_plugin_community::polls::Viewer;

#[test]
fn poll_html_escapes_by_construction() {
    let r = prig("poll_html");
    let mut s = spec(&r.clock);
    s.question = "<script>alert(1)</script>?".into();
    s.options[0] = "<img src=x onerror=alert(1)>".into();
    let id = r.p.create(MO, &s).unwrap();
    let html = r.p.html_for(&id, Viewer::Anonymous).unwrap();
    assert!(
        !html.contains("<script") && !html.contains("<img"),
        "{html}"
    );
    assert!(
        html.contains("&lt;script&gt;") && html.contains("(0 votes)"),
        "{html}"
    );
    assert!(html.starts_with(&format!("<section class=\"li-poll\" id=\"poll-{id}\">")));
}
