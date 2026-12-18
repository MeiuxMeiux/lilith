//! Seeded fuzz: hostile text and hrefs (<script>, javascript:, onerror=...) go in
//! through `post`, come out through the skin renderer, and the HTML holds only the
//! allowed tags and attributes with guard-approved hrefs.

mod common;

use common::{new, rig, ADA};
use serde_json::{json, Value};

const BAD: [&str; 14] = [
    "<script>alert(1)</script>",
    "javascript:alert(1)",
    "JaVaScRiPt:alert(1)",
    "java\tscript:alert(1)",
    "%6a%61vascript:alert(1)",
    "<img src=x onerror=alert(1)>",
    "\" onerror=\"alert(1)",
    "' onmouseover='x",
    "data:text/html,<script>alert(1)</script>",
    "vbscript:msgbox",
    "//evil.example/x",
    "https://nocturne.example/ok?a=1&b=<2>",
    "mailto:night@nocturne.example",
    "@ada </li></ol><iframe>",
];
const TAGS: [&str; 9] = ["ol", "li", "p", "a", "strong", "em", "u", "s", "code"];
const ATTRS: [&str; 4] = ["class", "id", "href", "rel"];

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.next() % xs.len()]
    }
}

fn body(r: &mut Lcg) -> Value {
    let spans: Vec<Value> = (0..1 + r.next() % 6)
        .map(|_| {
            let mut marks = vec![];
            for m in ["bold", "italic", "code", "strike", "underline"] {
                if r.next().is_multiple_of(3) {
                    marks.push(json!(m));
                }
            }
            if r.next().is_multiple_of(2) {
                marks.push(json!({ "link": { "href": r.pick(&BAD) } }));
            }
            json!({ "text": format!("{} {}", r.pick(&BAD), r.pick(&BAD)), "marks": marks })
        })
        .collect();
    Value::Array(spans)
}

fn href_ok(h: &str) -> bool {
    let l = h.to_ascii_lowercase();
    let scheme = l
        .split_once(':')
        .map(|(s, _)| s)
        .filter(|s| !s.contains('/'));
    !l.starts_with("//") && scheme.is_none_or(|s| ["http", "https", "mailto"].contains(&s))
}

/// Every `<` opens an allowed tag whose attributes are allowed and hrefs are safe.
fn audit(html: &str) {
    for tag in html.split('<').skip(1) {
        let inner = &tag[..tag.find('>').expect("unclosed tag")];
        let inner = inner.strip_prefix('/').unwrap_or(inner);
        let name = inner.split([' ', '>']).next().unwrap();
        assert!(TAGS.contains(&name), "tag {name} in {html}");
        let mut rest = &inner[name.len()..];
        while let Some(eq) = rest.find("=\"") {
            let attr = rest[..eq].trim();
            assert!(ATTRS.contains(&attr), "attr {attr} in {html}");
            let after = &rest[eq + 2..];
            let end = after.find('"').expect("unclosed attr");
            if attr == "href" {
                assert!(href_ok(&after[..end]), "href {} in {html}", &after[..end]);
            }
            rest = &after[end + 1..];
        }
        assert!(rest.trim().is_empty(), "stray attr text {rest:?} in {html}");
    }
}

#[test]
fn hostile_bodies_render_inert() {
    let (c, _) = rig("hostile_fuzz");
    c.set_comments("docs", true).unwrap();
    let mut r = Lcg(0x4e6f_6374_7572_6e65); // "Nocturne"
    let mut last = None;
    for i in 0..300 {
        let parent = if i % 4 == 0 { None } else { last.clone() };
        let id = c
            .post(&new("docs", parent.as_deref(), ADA, body(&mut r)))
            .unwrap();
        last = Some(id);
    }
    let html = c.render("docs").unwrap();
    audit(&html);
    assert!(
        html.contains("href=\"https://nocturne.example/ok?a=1&amp;b="),
        "safe links survive"
    );
    for c in c.thread("docs").unwrap().comments {
        audit(&c.body.html());
    }
}

#[test]
fn malformed_bodies_are_refused() {
    let (c, _) = rig("hostile_shape");
    c.set_comments("docs", true).unwrap();
    for b in [
        json!("<b>raw html</b>"),
        json!([]),
        json!([{ "text": "" }]),
        json!([{ "text": "x", "marks": ["image"] }]),
        json!([{ "kind": "embed", "host": "evil.example", "id": "x" }]),
        json!([{ "text": "x".repeat(10_001) }]),
        Value::Array((0..201).map(|_| json!({ "text": "x" })).collect()),
    ] {
        assert!(c.post(&new("docs", None, ADA, b.clone())).is_err(), "{b}");
    }
}
