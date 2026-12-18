//! URL allowlist: a table of hostile URLs, every one refused by both guards.
use lilith_skin::render::{safe_href, safe_src};

const HOSTILE: &[&str] = &[
    // Net paths and slash tricks.
    "//evil.test",
    "\\\\evil.test",
    "/\\evil.test/x",
    "\\/evil.test",
    "\\\\/evil.test",
    "/\\/evil.test",
    // Leading NUL / whitespace / control, then a net path or scheme.
    "\u{0}\\\\evil.test",
    "\u{0}//evil.test",
    " //evil.test",
    "  /\\evil.test",
    "\t/\n/evil.test",
    "\u{1f}//evil.test",
    "\u{7f}//evil.test",
    "\u{a0}//evil.test",
    "\u{2028}//evil.test",
    " /pricing",
    "/pricing ",
    "/a\u{0}b",
    // Percent-encoded forms.
    "%2F%2Fevil.test",
    "%2f/evil.test",
    "/%2Fevil.test",
    "/%5Cevil.test",
    "%5C%5Cevil.test",
    "%00//evil.test",
    "%20//evil.test",
    "%09/%0a/evil.test",
    "%252F%252Fevil.test",
    "/%25%35%43evil.test",
    "javascript%3Aalert(1)",
    "https%3A%2F%2Fevil.test",
    // Schemes off the allowlist, in disguise.
    "javascript:alert(1)",
    " JaVaScRiPt:alert(1)",
    "jav\tascript:alert(1)",
    "java\u{0}script:x",
    "vbscript:x",
    "data:text/html,<script>",
    "file:///etc/hosts",
    "blob:https://ok.test/x",
    "ftp://evil.test",
    "1abc:x",
    "a b:x",
    // Allowed schemes, abused.
    "https:evil.test",
    "https:/evil.test",
    "https:\\\\evil.test",
    "https:///evil.test",
    "https://ok.test@evil.test/",
    "https://ok.test%40evil.test/",
    "https://ok.test\\@evil.test/",
    "https://%65vil.test/",
    "http://ok.test\u{0}.evil.test/",
    "mailto:",
    "mailto://evil.test",
    "",
];

#[test]
fn hostile_urls_are_refused() {
    for u in HOSTILE {
        assert_eq!(safe_href(u), None, "href {u:?}");
        assert_eq!(safe_src(u), None, "src {u:?}");
    }
}

#[test]
fn good_urls_pass() {
    for u in [
        "https://ok.test/p?q=1&r=2",
        "http://ok.test:8080/x#y",
        "HTTPS://ok.test",
        "mailto:hi@ok.test",
        "/pricing#x",
        "/media/my%20file.png",
        "#top",
        "?page=2",
        "docs/intro",
        "/a/b:c",
    ] {
        assert_eq!(safe_href(u).as_deref(), Some(u), "href {u:?}");
    }
    for u in ["/media/a.png", "/m/b%20c.webp", "img/x.webp"] {
        assert_eq!(safe_src(u).as_deref(), Some(u), "src {u:?}");
    }
    for u in ["https://ok.test/a.png", "mailto:a@b.test"] {
        assert_eq!(safe_src(u), None, "absolute src {u:?}");
    }
}

#[test]
fn call_and_text_links_are_allowed_but_script_is_not() {
    for ok in ["tel:+17274582572", "sms:+17274582572", "mailto:a@b.test"] {
        assert_eq!(safe_href(ok).as_deref(), Some(ok), "{ok}");
    }
    for bad in [
        "javascript:alert(1)",
        "tel:",
        "sms://x",
        "tel: +1",
        "data:text/html,x",
    ] {
        assert!(safe_href(bad).is_none(), "{bad}");
    }
}
