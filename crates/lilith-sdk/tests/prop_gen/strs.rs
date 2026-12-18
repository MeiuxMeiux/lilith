//! Hostile strings and URLs. Pieces cover markup, quotes, NUL, bidi/zero-width, entity
//! and percent encodings, and every scheme spelling the URL guard must refuse.
use super::Rng;

#[rustfmt::skip]
const TEXT: &[&str] = &[
    "<", ">", "&", "\"", "'", "`", "=", "/", "\\", "\0", " ", "\t", "\n", "\r",
    "\u{202e}", "\u{200b}", "\u{200d}", "\u{feff}", "\u{2028}", "\u{a0}", "\u{301}", "\u{1f319}",
    "<script>alert(1)</script>", "<SCRIPT src=//evil.test>", "</p>", "</li-textfx>", "<!--", "-->",
    "\"><img src=x onerror=alert(1)>", "' onmouseover='x", " onload=x ", "style=color:red",
    "&lt;", "&amp;", "&#106;", "&#x3c;", "&quot;", "javascript:alert(1)", "{{ x }}", "{% if %}",
    "Nocturne", "night", "a", "1",
];

#[rustfmt::skip]
const SCHEMES: &[&str] = &[
    "javascript:", "JaVaScRiPt:", " javascript:", "\tjavascript:", "java\tscript:", "java\nscript:",
    "\u{0}javascript:", "\u{1}javascript:", "\u{a0}javascript:", "javascript&colon;", "&#106;avascript:",
    "&#x6a;avascript:", "%6aavascript:", "jav%61script:", "javascript%3a", "%256aavascript:",
    "data:text/html,", "DATA:image/svg+xml,", "vbscript:", "VbScRiPt:", "file:", "ftp://",
    "http://", "https://", "HTTPS://", "mailto:", "MailTo:", "http:", "https:/", "//", "///",
    "\\\\", "/\\", "\\/", "%2F%2F", "%2f%5c", "/%2F", "/", "./", "../", "?", "#", "",
];

#[rustfmt::skip]
const TAIL: &[&str] = &[
    "nocturne.test", "evil.test", "ok.test@evil.test", "a%40b.test", "/x", "/a/b?c=d#e",
    "?q=<script>", "#\"onload=", "alert(1)", "%0a", "%09", "%00", "%25%32%66", "%E2%80%AE",
    "x\"y", "x'y", "x>y", ":", "@", " ", "\u{200b}", "night@nocturne.test",
];

/// A text value: 0..6 pieces, sometimes a huge one.
pub fn text(r: &mut Rng) -> String {
    let mut s = String::new();
    for _ in 0..r.below(7) {
        s.push_str(r.pick::<&str>(TEXT));
    }
    if r.one_in(64) {
        let p = *r.pick(TEXT);
        s.push_str(&p.repeat(4096 / p.len().max(1)));
    }
    s
}

/// A short single-line label (still hostile).
pub fn label(r: &mut Rng) -> String {
    let s = text(r);
    s.chars().take(60).collect()
}

/// Exactly `n` chars of mixed width (multi-byte included) to probe char-count caps.
pub fn chars(r: &mut Rng, n: usize) -> String {
    const C: &[char] = &['a', '<', '&', '\u{1f319}', '\u{e9}', '"', 'z'];
    (0..n).map(|_| *r.pick(C)).collect()
}

/// A URL: a scheme spelling, then 0..3 tail pieces; sometimes plain hostile text.
pub fn url(r: &mut Rng) -> String {
    if r.one_in(8) {
        return text(r);
    }
    let mut s = r.pick(SCHEMES).to_string();
    for _ in 0..r.below(4) {
        s.push_str(r.pick::<&str>(TAIL));
    }
    if r.one_in(200) {
        s.push_str(&"a".repeat(2100));
    }
    s
}

/// One of `xs` most of the time, else hostile text.
pub fn one_of(r: &mut Rng, xs: &[&str]) -> String {
    if r.one_in(4) {
        text(r)
    } else {
        r.pick(xs).to_string()
    }
}
