//! Property: no user text reaches output unescaped. A seeded loop puts hostile random
//! strings in every text field of every block kind; the output may contain only the
//! renderer's own tags and attributes, no stray quotes or '>' in text, and no
//! dangerous link schemes.

mod common;

use common::html::check;
use lilith_plugin_content::{render, RenderCfg};
use serde_json::{json, Value};

const PAYLOADS: &[&str] = &[
    "<script>alert(1)</script>",
    "\"><img src=x onerror=alert(1)>",
    "javascript:alert(1)",
    " JaVaScRiPt:alert(1)",
    "java\tscript:x",
    "data:text/html,<b>",
    "//evil.test",
    "\\\\evil",
    "'onmouseover='x",
    "&lt;b&gt;",
    "</p><p>",
    "\u{0}",
    "<!--",
    "]]>",
    "poll",
    "/\\evil.test",
    "%2F%2Fevil.test",
    "https://video.nocturne.test/v/",
];
const CHARS: &[char] = &[
    '<', '>', '"', '\'', '&', '/', '=', ':', ' ', 'a', 'Z', '1', '\n', 'é',
];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[(self.next() % xs.len() as u64) as usize]
    }
    fn text(&mut self) -> String {
        let mut s = String::new();
        for _ in 0..(self.next() % 4) {
            if self.next().is_multiple_of(2) {
                s.push_str(self.pick(PAYLOADS));
            } else {
                (0..self.next() % 8).for_each(|_| s.push(self.pick(CHARS)));
            }
        }
        s
    }
}

fn blocks(r: &mut Rng) -> Vec<Value> {
    let mut t = || r.text();
    let link = json!({"label": t(), "href": t()});
    let img = json!({"src": t(), "alt": t()});
    vec![
        json!({"kind": "rich_text", "spans": [{"text": t(), "marks": ["bold", "strike", {"link": {"href": t()}}]}]}),
        json!({"kind": "heading", "level": 2, "text": t()}),
        json!({"kind": "image", "src": t(), "alt": t()}),
        json!({"kind": "gallery", "images": [img.clone(), img]}),
        json!({"kind": "hero", "title": t(), "text": t(), "cta": link.clone()}),
        json!({"kind": "cta", "label": t(), "href": t()}),
        json!({"kind": "embed", "url": t(), "title": t()}),
        json!({"kind": "code", "lang": t(), "code": t()}),
        json!({"kind": "quote", "text": t(), "cite": t()}),
        json!({"kind": "list", "items": [t(), t()]}),
        json!({"kind": "columns", "columns": [[{"kind": "quote", "text": t()}]]}),
        json!({"kind": "plugin", "name": t(), "text": t()}),
        json!({"kind": t(), "text": t()}),
    ]
}

#[test]
fn no_user_html_reaches_output() {
    let cfg = RenderCfg {
        embed_hosts: vec!["video.nocturne.test".into()],
        ..Default::default()
    };
    let mut r = Rng(0x5eed_c602_0000_0001);
    for i in 0..2000 {
        let doc = blocks(&mut r);
        let html = render(&doc, &cfg);
        if let Err(e) = check(&html) {
            panic!("iteration {i}: {e}\n{html}");
        }
    }
}

#[test]
fn checker_catches_raw_html() {
    assert!(check("<p>ok</p>").is_ok());
    assert!(check("<script>x</script>").is_err());
    assert!(check("<p onclick=\"x\">a</p>").is_err());
    assert!(check("<p>\"</p>").is_err());
    assert!(check("<a href=\"javascript:x\">a</a>").is_err());
    assert!(check("<a href=\"%2F%2Fevil.test\">a</a>").is_err());
    assert!(check("<iframe src=\"https://evil.test/embed/a\"></iframe>").is_err());
}
