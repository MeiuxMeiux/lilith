//! Random stored blocks (raw JSON, the shape import reads): every kind with hostile
//! strings, then mutations (dropped key, wrong type, unknown key/kind, junk value),
//! columns nested past the depth cap, huge arrays, Links/TextFx around their caps.
use super::junk::{junk, nest};
use super::strs::{chars, label, one_of, text, url};
use super::Rng;
use lilith_skin::render::{LINKS_MAX_ITEMS, LINKS_MAX_LABEL, MAX_DEPTH, TEXTFX_MAX_TEXT};
use serde_json::{json, Value};

pub const EMBED_HOST: &str = "video.nocturne.test";
#[rustfmt::skip]
const KINDS: &[&str] = &[
    "rich_text", "heading", "image", "gallery", "hero", "cta", "embed", "code", "quote", "list",
    "columns", "plugin", "text_fx", "links", "raw_html", "Heading", "", "script",
];
const MARKS: &[&str] = &[
    "bold",
    "italic",
    "underline",
    "strike",
    "code",
    "blink",
    "Bold",
];
#[rustfmt::skip]
const EFFECTS: &[&str] = &["type", "type+dust", "scramble", "nope", "glitch+dust+wipe+type+x"];
#[rustfmt::skip]
const EMBEDS: &[&str] = &[
    "https://video.nocturne.test/v/night_01", "https://VIDEO.nocturne.test/embed/a-1?x=1",
    "https://evil.test/v/x1", "https://video.nocturne.test@evil.test/v/x", "https://video.nocturne.test/",
    "http://video.nocturne.test/v/x", "https://video.nocturne.test/v/a\"b", "javascript:alert(1)",
];

fn s(r: &mut Rng) -> Value {
    json!(text(r))
}
fn u(r: &mut Rng) -> Value {
    json!(url(r))
}
fn img(r: &mut Rng) -> Value {
    json!({"src": url(r), "alt": text(r)})
}
fn many(r: &mut Rng, f: fn(&mut Rng) -> Value) -> Value {
    let n = if r.one_in(200) { 3000 } else { r.below(5) };
    Value::Array((0..n).map(|_| f(r)).collect())
}

fn span(r: &mut Rng) -> Value {
    let mut marks: Vec<Value> = (0..r.below(4)).map(|_| json!(one_of(r, MARKS))).collect();
    if r.one_in(2) {
        marks.push(json!({"link": {"href": url(r)}}));
    }
    json!({"text": text(r), "marks": marks})
}

/// At the cap, one over, or a plain label.
fn capped(r: &mut Rng, cap: usize) -> String {
    let n = cap + r.below(2);
    if r.one_in(4) {
        chars(r, n)
    } else {
        label(r)
    }
}

fn link_item(r: &mut Rng) -> Value {
    let mut v = json!({"label": capped(r, LINKS_MAX_LABEL), "href": url(r)});
    if r.one_in(2) {
        v["note"] = json!(text(r));
    }
    v
}

fn valid(r: &mut Rng, kind: &str, depth: usize) -> Value {
    let mut v = match kind {
        "rich_text" => json!({"spans": many(r, span)}),
        "heading" => json!({"level": r.next() as u8, "text": s(r)}),
        "image" => img(r),
        "gallery" => json!({"images": many(r, img)}),
        "hero" => json!({"title": s(r), "text": s(r), "cta": {"label": s(r), "href": u(r)}}),
        "cta" => json!({"label": s(r), "href": u(r)}),
        "embed" => {
            json!({"url": if r.one_in(2) { one_of(r, EMBEDS) } else { url(r) }, "title": s(r)})
        }
        "code" => json!({"lang": label(r), "code": s(r)}),
        "quote" => json!({"text": s(r), "cite": s(r)}),
        "list" => json!({"ordered": r.one_in(2), "items": many(r, s)}),
        "columns" => {
            let mut cols = vec![];
            for _ in 0..r.below(3) + 1 {
                let n = r.below(3);
                cols.push((0..n).map(|_| block(r, depth + 1)).collect::<Vec<_>>());
            }
            json!({ "columns": cols })
        }
        "plugin" => json!({"name": label(r), "text": s(r)}),
        "text_fx" => {
            let t = capped(r, TEXTFX_MAX_TEXT);
            json!({"text": t, "effect": one_of(r, EFFECTS), "seed": r.next() as u32, "level": r.below(9)})
        }
        "links" => {
            let n = if r.one_in(6) {
                LINKS_MAX_ITEMS + r.below(2)
            } else {
                r.below(5)
            };
            json!({"title": label(r), "items": (0..n).map(|_| link_item(r)).collect::<Vec<_>>()})
        }
        _ => json!({"html": "<script>alert(1)</script>", "text": s(r)}),
    };
    v["kind"] = json!(kind);
    v
}

fn mutate(r: &mut Rng, v: &mut Value) {
    let Value::Object(m) = v else { return };
    let keys: Vec<String> = m.keys().cloned().collect();
    let k = r.pick(&keys).clone();
    match r.below(4) {
        0 => drop(m.remove(&k)),
        1 => drop(m.insert(k, junk(r, 0))),
        2 => drop(m.insert(label(r), junk(r, 0))),
        _ => drop(m.insert("kind".into(), json!(text(r)))),
    }
}

/// One raw block; `depth` bounds generation (columns stop recursing past the cap).
pub fn block(r: &mut Rng, depth: usize) -> Value {
    if r.one_in(40) {
        return junk(r, 0);
    }
    if r.one_in(60) {
        return nest(MAX_DEPTH + r.below(8));
    }
    let kinds = if depth > MAX_DEPTH + 1 {
        &KINDS[..10]
    } else {
        KINDS
    };
    let kind = *r.pick(kinds);
    let mut v = valid(r, kind, depth);
    (0..usize::from(r.one_in(4)) + usize::from(r.one_in(8))).for_each(|_| mutate(r, &mut v));
    v
}

/// A document body: 0..6 blocks.
pub fn body(r: &mut Rng) -> Vec<Value> {
    (0..r.below(7)).map(|_| block(r, 0)).collect()
}
