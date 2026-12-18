//! Q13-02b: properties of import-side sanitize and block lowering over random raw JSON
//! (hostile strings, wrong types, unknown kinds, deep columns, huge arrays; see prop_gen).
mod prop_gen;
use lilith_plugin_content::blocks::lower_all;
use lilith_plugin_content::portable::{markdown, sanitize, Doc};
use lilith_plugin_content::{render, ContentBlock, RenderCfg};
use prop_gen::html::check;
use prop_gen::json::{body, EMBED_HOST};
use prop_gen::junk::{keys, nest};
use prop_gen::run;
use serde_json::Value;

#[rustfmt::skip]
const FIELDS: &[&str] = &[
    "kind", "spans", "text", "marks", "link", "href", "level", "src", "alt", "images", "title",
    "cta", "label", "url", "lang", "code", "cite", "ordered", "items", "columns", "name",
    "effect", "seed", "note",
];

fn cfg() -> RenderCfg {
    RenderCfg {
        embed_hosts: vec![EMBED_HOST.into()],
        ..Default::default()
    }
}

fn doc(body: Vec<Value>) -> Doc {
    Doc {
        id: "01PROP".into(),
        kind: "page".into(),
        slug: "p".into(),
        parent: String::new(),
        title: "<b>t</b>".into(),
        status: "draft".into(),
        order: 0,
        publish_at: None,
        published_at: None,
        settings: Default::default(),
        media: vec![],
        body,
    }
}

#[test]
fn clean_is_typed_idempotent_and_drops_unknown_fields() {
    let c = cfg();
    run("sanitize", |r| {
        let raw = body(r);
        let out = sanitize::clean(&raw, &c);
        if out.len() != raw.len() {
            return Err(format!("{} blocks in, {} out", raw.len(), out.len()));
        }
        if let Some(b) = out.iter().find(|b| ContentBlock::parse(b).is_none()) {
            return Err(format!("clean emitted an untyped block {b}"));
        }
        let mut ks = Vec::new();
        out.iter().for_each(|b| keys(b, &mut ks));
        if let Some(k) = ks.iter().find(|k| !FIELDS.contains(&k.as_str())) {
            return Err(format!("field {k:?} survived clean"));
        }
        if sanitize::clean(&out, &c) != out {
            return Err(format!("clean not idempotent on {raw:?}"));
        }
        Ok(())
    });
}

#[test]
fn raw_and_cleaned_bodies_render_safe_html() {
    let c = cfg();
    run("render", |r| {
        let raw = body(r);
        let clean = sanitize::clean(&raw, &c);
        for (what, b) in [("raw", &raw), ("clean", &clean)] {
            let h = render(b, &c);
            check(&h, &[EMBED_HOST]).map_err(|e| format!("{what}: {e}\nbody {b:?}\nhtml {h}"))?;
        }
        if lower_all(&raw, &c).len() != raw.len() {
            return Err("lowering dropped a block".into());
        }
        Ok(())
    });
}

#[test]
fn markdown_never_panics_and_keeps_the_heading() {
    run("markdown", |r| {
        let md = markdown(&doc(body(r)));
        md.starts_with("# <b>t</b>\n")
            .then_some(())
            .ok_or_else(|| format!("bad head {md:.40}"))
    });
}

#[test]
fn columns_past_the_cap_become_placeholders() {
    let c = cfg();
    for k in 0..lilith_plugin_content::blocks::MAX_DEPTH + 6 {
        let out = sanitize::clean(&[nest(k)], &c);
        let s = out[0].to_string();
        let deep = k > lilith_plugin_content::blocks::MAX_DEPTH;
        assert_eq!(s.contains("\"deep\""), !deep, "k={k}: {s}");
        assert_eq!(s.contains(lilith_plugin_content::blocks::PLACEHOLDER), deep);
        check(&render(&out, &c), &[]).unwrap();
    }
}
