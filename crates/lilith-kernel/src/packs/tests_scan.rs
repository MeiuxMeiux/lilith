//! SEC1-U2: the HTML/SVG scan closes three denylist gaps (named entities, form feed before
//! a handler, unquoted or CSS refs to other origins). Refuse, never rewrite.

use super::scan::check;
use super::Reject;

fn refused(name: &str, body: &str) -> Reject {
    check(name, body.as_bytes()).expect_err(body)
}

#[test]
fn named_entities_are_decoded_before_scheme_checks() {
    for b in [
        "<a href=\"java&Tab;script:go()\">x</a>",
        "<a href=\"java&NewLine;script&colon;go()\">x</a>",
        "<a href=\"javascript&colon go()\">x</a>",
        "<a href=\"&#x6A;ava&Tab;script&#58;go()\">x</a>",
        "<a href=\"vb&tab;script:x\">x</a>",
    ] {
        assert_eq!(
            refused("files/m.html", b),
            Reject::ScriptUrl("files/m.html".into())
        );
    }
}

#[test]
fn form_feed_separates_attributes() {
    for b in [
        "<img src=a.png\x0conerror=go()>",
        "<p\x0conclick='go()'>x</p>",
    ] {
        assert_eq!(
            refused("files/m.html", b),
            Reject::EventHandler("files/m.html".into())
        );
    }
    let r = refused(
        "files/i.svg",
        "<svg><image\x0chref=\"https://x.test/a.png\"/></svg>",
    );
    assert!(
        matches!(r, Reject::Svg { ref why, .. } if why == "external reference"),
        "{r}"
    );
}

#[test]
fn unquoted_and_css_refs_to_other_origins_are_refused() {
    let ext = |r: &Reject| matches!(r, Reject::Script { why, .. } if why == "external reference");
    for b in [
        "<img src=https://x.test/a.png>",
        "<img src=//x.test/a.png>",
        "<img src=\"https://x.test/a.png\">",
        "<img srcset=\"a.png 1x, https://x.test/b.png 2x\">",
        "<link rel=stylesheet href=https://x.test/a.css>",
        "<style>@import 'https://x.test/a.css';</style>",
        "<p style=\"background:url(https://x.test/a.png)\">x</p>",
        "<img src=&#104;ttps://x.test/a.png>",
    ] {
        let r = refused("files/m.html", b);
        assert!(ext(&r), "{b}: {r}");
    }
    for b in [
        "@import url(//x.test/a.css);",
        "a{background:url( \"http://x.test/a\" )}",
    ] {
        let r = refused("files/a.css", b);
        assert!(ext(&r), "{b}: {r}");
    }
    for b in [
        "<svg><image href=https://x.test/a.png /></svg>",
        "<svg><image xlink:href=a.png /></svg>",
        "<svg><style>@import 'a.css';</style></svg>",
    ] {
        let r = refused("files/i.svg", b);
        assert!(
            matches!(r, Reject::Svg { ref why, .. } if why == "external reference"),
            "{b}: {r}"
        );
    }
}

#[test]
fn local_refs_and_plain_links_still_pass() {
    for (n, b) in [
        (
            "files/m.html",
            "<img src=logo.png srcset=\"a.png 1x, b.png 2x\"><a href=/x>x</a>",
        ),
        (
            "files/m.html",
            "<a href=\"https://nocturne.test/\">site</a> AT&T &amp; co",
        ),
        (
            "files/a.css",
            "@import 'base.css'; a{background:url(img/a.png)}",
        ),
        (
            "files/i.svg",
            "<svg><use href=#a /><path fill=\"url(#g)\" d=\"M0 0\"/></svg>",
        ),
        (
            "files/m.html",
            "<p>Use a\x0cform feed; one = 1, online.</p>",
        ),
    ] {
        check(n, b.as_bytes()).unwrap_or_else(|e| panic!("{b}: {e}"));
    }
}

/// SEC1-U2B: CSS backslash escapes are decoded before url()/@import/expression checks.
#[rustfmt::skip]
#[test]
fn css_escapes_are_decoded_before_css_checks() {
    let why = |n: &str, b: &str| match refused(n, b) {
        Reject::Script { why, .. } | Reject::Svg { why, .. } => why,
        r => panic!("{b}: {r}"),
    };
    let (su, si) = (r#"<p style="background:url(https://x.test/a)">"#, "<style>@import 'https://x.test/a.css';</style>");
    let (cu, ce) = ("a{background:url(//x.test/a)}", "a{width:expression(go())}");
    for (n, plain, escaped) in [
        ("m.html", su, r#"<p style="background:\75 rl(https://x.test/a)">"#),
        ("m.html", su, r#"<p style="background:\000075rl(https://x.test/a)">"#),
        ("m.html", su, r#"<p style="background:u&#92;72l(https://x.test/a)">"#),
        ("m.html", si, r"<style>@\69mport 'https://x.test/a.css';</style>"),
        ("a.css", cu, r"a{background:u\72l(//x.test/a)}"),
        ("a.css", cu, r"a{background:\55 RL(\2f\2fx.test/a)}"),
        ("a.css", ce, "a{width:e\\78\r\npression(go())}"),
        ("i.svg", "<svg><style>@import 'a.css';</style></svg>", r"<svg><style>@\69mport 'a.css';</style></svg>"),
    ] {
        let n = format!("files/{n}");
        assert_eq!(why(&n, plain), why(&n, escaped), "{escaped}");
    }
    for b in [
        r#"a::after{content:"\26 \"q\""} b{background:url(img/a\.png)}"#,
        "a::before{content:'\\201C it\\'s\\201D \\\n'} c{font-family:\"\\0\"}",
    ] {
        check("files/a.css", b.as_bytes()).unwrap_or_else(|e| panic!("{b}: {e}"));
    }
}
