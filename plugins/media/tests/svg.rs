//! SVG: plain drawings pass (comments stripped); anything that can run or fetch is refused.
use lilith_plugin_media::svg::sanitize;

const OK: &str = r##"<?xml version="1.0"?><!-- Nocturne logo -->
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">
<defs><linearGradient id="g"/></defs><rect fill="url(#g)" width="10" height="10"/>
<use href="#g"/></svg>"##;

#[test]
fn a_plain_drawing_passes_without_comments() {
    let out = String::from_utf8(sanitize(OK.as_bytes()).unwrap()).unwrap();
    assert!(out.contains("<rect"));
    assert!(!out.contains("Nocturne logo") && !out.contains("<?xml"));
}

#[test]
fn hazards_are_refused() {
    let bad = [
        r#"<svg><script>alert(1)</script></svg>"#,
        r#"<svg><SCRIPT >x</SCRIPT></svg>"#,
        r#"<svg onload="x()"></svg>"#,
        r#"<svg><rect ONclick ="x()"/></svg>"#,
        r#"<svg><a href="javascript:x()"/></svg>"#,
        r#"<svg><a href="java&#115;cript:x()"/></svg>"#,
        r#"<svg><image href="https://tracker.example/p.png"/></svg>"#,
        r#"<svg><image xlink:href="data:image/png;base64,AAAA"/></svg>"#,
        r#"<svg><foreignObject><div/></foreignObject></svg>"#,
        r#"<svg><style>@import url(https://x.example/a.css);</style></svg>"#,
        r#"<svg><rect fill="url(https://x.example/#a)"/></svg>"#,
        r#"<svg><set attributeName="href" to="javascript:x()"/></svg>"#,
        r#"<!DOCTYPE svg [<!ENTITY a "aaaa">]><svg>&a;</svg>"#,
        r#"<svg><!-- unterminated"#,
        r#"<html>not svg</html>"#,
    ];
    for b in bad {
        assert!(sanitize(b.as_bytes()).is_err(), "should refuse: {b}");
    }
    assert!(sanitize(&[0xff, 0xfe, b'<']).is_err(), "not UTF-8");
}

#[test]
fn namespace_prefixed_hazards_are_refused_and_editor_tags_pass() {
    let bad = [
        r#"<svg xmlns:x="http://www.w3.org/2000/svg"><x:script>alert(1)</x:script></svg>"#,
        r#"<svg><x:foreignObject><div/></x:foreignObject></svg>"#,
        r#"<svg>< x:SCRIPT>x</ x:SCRIPT></svg>"#,
        r#"<x:svg xmlns:x="http://www.w3.org/2000/svg"><x:script>x</x:script></x:svg>"#,
    ];
    for b in bad {
        assert!(sanitize(b.as_bytes()).is_err(), "should refuse: {b}");
    }
    let editor = r#"<svg xmlns:sodipodi="http://example.invalid/s"><sodipodi:namedview id="v"/><rect/></svg>"#;
    assert!(sanitize(editor.as_bytes()).is_ok());
}
