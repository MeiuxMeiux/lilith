//! Seeded fuzz: hostile strings in every text and URL field of the rich variants.
//! Output may hold only the renderer's tags/attributes, no stray `<>"'` in text, no
//! `on*=` attribute, and no src/href that leaves the origin (frames: allowlist only).
use lilith_skin::render::{Block, RenderOpts};

#[rustfmt::skip]
const PAYLOADS: &[&str] = &[
    "<script>alert(1)</script>", "\"><img src=x onerror=alert(1)>", "javascript:alert(1)",
    " JaVaScRiPt:x", "java\tscript:x", "//evil.test",
    "\\\\evil.test", "/\\evil.test", "\u{0}//evil.test",
    "%2F%2Fevil.test", "/%5Cevil.test", "'onmouseover='x",
    "</p>", "https://a@evil.test", "video.nocturne.test",
    "rust", "&quot;", "\u{a0}",
];
#[rustfmt::skip]
const CHARS: &[char] = &[
    '<', '>', '"', '\'', '&', '/', '\\', '=', ':', '%', ' ', 'a', '1', '\0',
];
#[rustfmt::skip]
const TAGS: &[&str] = &[
    "p", "a", "span", "strong", "em", "u", "s", "code", "pre", "iframe", "div", "img", "h1", "section",
];
#[rustfmt::skip]
const ATTRS: &[&str] = &[
    "href", "rel", "class", "data-lang", "src", "title", "loading", "sandbox", "referrerpolicy", "allow", "alt", "data-island",
];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn t(&mut self) -> String {
        let mut s = String::new();
        for _ in 0..self.next() % 4 {
            if self.next().is_multiple_of(2) {
                s.push_str(PAYLOADS[(self.next() % PAYLOADS.len() as u64) as usize]);
            } else {
                (0..self.next() % 6)
                    .for_each(|_| s.push(CHARS[(self.next() % CHARS.len() as u64) as usize]));
            }
        }
        s
    }
}

/// Built from JSON, so the serde shape of every rich variant is exercised too.
fn doc(r: &mut Rng) -> Vec<Block> {
    let mut t = || r.t();
    serde_json::from_value(serde_json::json!([
        {"kind": "rich_text", "spans": [{"text": t(), "marks": ["bold", "code", {"link": {"href": t()}}]}]},
        {"kind": "code", "lang": t(), "text": t()},
        {"kind": "embed", "host": t(), "id": t(), "title": t()},
        {"kind": "gallery", "images": [{"src": t(), "alt": t()}, {"src": t()}]},
        {"kind": "columns", "columns": [[{"kind": "paragraph", "text": t()}], []]},
        {"kind": "hero", "title": t(), "text": t(), "cta": {"label": t(), "href": t()}},
    ]))
    .unwrap()
}

/// The URL leaves the origin: anything but a plain relative path (fuzz never makes http).
fn offsite(tag: &str, v: &str) -> bool {
    if tag == "iframe" {
        return !v.starts_with("https://video.nocturne.test/embed/");
    }
    let d = v.replace("&amp;", "&").to_lowercase();
    let d = d.replace("%2f", "/").replace("%5c", "\\");
    let d = d.trim_start_matches(|c: char| c <= ' ' || c.is_whitespace());
    let head = &d[..d.find(['/', '?', '#']).unwrap_or(d.len())];
    d.starts_with("//") || d.starts_with("/\\") || d.contains(['\\', '\0']) || head.contains(':')
}

fn check(html: &str) -> Result<(), String> {
    let mut rest = html;
    while let Some(i) = rest.find(['<', '>', '"', '\'']) {
        if rest.as_bytes()[i] != b'<' {
            return Err(format!("stray {:?}", &rest[i..i + 1]));
        }
        let end = rest[i..].find('>').ok_or("unclosed")? + i;
        let body = rest[i + 1..end].trim_start_matches('/');
        let (tag, mut attrs) = body.split_once(' ').unwrap_or((body, ""));
        if !TAGS.contains(&tag) {
            return Err(format!("tag {tag:?}"));
        }
        while !attrs.is_empty() {
            let (a, after) = attrs.split_once("=\"").ok_or("attr")?;
            let (v, after) = after.split_once('"').ok_or("value")?;
            if !ATTRS.contains(&a) || a.starts_with("on") || v.contains(['<', '>', '\'']) {
                return Err(format!("attr {a:?}={v:?}"));
            }
            if (a == "href" || a == "src") && offsite(tag, v) {
                return Err(format!("offsite {tag} {a}={v:?}"));
            }
            attrs = after.strip_prefix(' ').unwrap_or(after);
        }
        rest = &rest[end + 1..];
    }
    Ok(())
}

#[test]
fn no_unescaped_text_and_no_offsite_urls() {
    let o = RenderOpts {
        embed_hosts: vec!["video.nocturne.test".into()],
    };
    let mut r = Rng(0x5eed_0309_c000_0001);
    for i in 0..3000 {
        let html: String = doc(&mut r).iter().map(|b| b.html_with(&o)).collect();
        if let Err(e) = check(&html) {
            panic!("iteration {i}: {e}\n{html}");
        }
    }
}

#[test]
fn checker_catches_bad_output() {
    assert!(check("<p>ok</p>").is_ok());
    for bad in [
        "<script>x</script>",
        "<p onclick=\"x\">a</p>",
        "<p>\"</p>",
        "<p>'</p>",
        "<a href=\"//evil.test\">a</a>",
        "<a href=\"javascript:x\">a</a>",
        "<img src=\"/\\evil\">",
        "<iframe src=\"https://evil.test/embed/a\"></iframe>",
    ] {
        assert!(check(bad).is_err(), "{bad}");
    }
}
