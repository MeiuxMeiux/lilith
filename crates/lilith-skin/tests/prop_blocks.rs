//! Q13-02a: properties of block rendering over random trees (seeded; see prop_gen).
mod prop_gen;
use lilith_skin::render::{Block, RenderOpts, MAX_DEPTH, TEXTFX_EFFECTS, TEXTFX_MAX_CHAIN};
use prop_gen::blocks::{block, nest, EMBED_HOST};
use prop_gen::html::{check, unesc};
use prop_gen::run;
use prop_gen::strs::text;

fn opts() -> RenderOpts {
    RenderOpts {
        embed_hosts: vec![EMBED_HOST.into()],
    }
}

/// Escaped form of every text a top-level block must show verbatim.
fn shown(b: &Block) -> Vec<&str> {
    match b {
        Block::Heading { text, .. } | Block::Paragraph { text } | Block::Island { text, .. } => {
            vec![text]
        }
        Block::Code { text, .. } => vec![text],
        Block::List { items, .. } => items.iter().map(String::as_str).collect(),
        Block::Quote { text, cite } => [Some(text.as_str()), cite.as_deref()]
            .into_iter()
            .flatten()
            .collect(),
        Block::Hero { title, .. } => vec![title],
        Block::Cta { label, .. } => vec![label],
        Block::Embed { title, .. } => vec![title],
        _ => vec![],
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

#[test]
fn random_trees_render_safe_balanced_and_escaped() {
    let o = opts();
    run("blocks", |r| {
        let doc: Vec<Block> = (0..r.below(6) + 1).map(|_| block(r, 0)).collect();
        for b in &doc {
            let h = b.html_with(&o);
            check(&h, &[EMBED_HOST]).map_err(|e| format!("{e}\nblock {b:?}\nhtml {h}"))?;
            if b.html() != b.html_with(&RenderOpts::default()) {
                return Err("html() differs from default opts".into());
            }
            for s in shown(b) {
                if !h.contains(&esc(s)) {
                    return Err(format!("text {s:?} not shown escaped in {h}"));
                }
            }
        }
        Ok(())
    });
}

#[test]
fn serde_round_trip_renders_identically() {
    let o = opts();
    run("serde", |r| {
        let b = block(r, 0);
        let j = serde_json::to_string(&b).map_err(|e| e.to_string())?;
        let back: Block = serde_json::from_str(&j).map_err(|e| format!("{e} in {j}"))?;
        (back == b && back.html_with(&o) == b.html_with(&o))
            .then_some(())
            .ok_or_else(|| format!("round trip changed {b:?}"))
    });
}

#[test]
fn columns_past_max_depth_render_nothing_inside() {
    run("depth", |r| {
        let k = r.below(MAX_DEPTH + 5);
        let t = text(r);
        let h = nest(k, Block::Paragraph { text: t.clone() }).html();
        check(&h, &[])?;
        let cols = h.matches("<div class=\"li-columns\">").count();
        let para = h.contains(&format!("<p>{}</p>", esc(&t)));
        (cols == k.min(MAX_DEPTH) && para == (k <= MAX_DEPTH))
            .then_some(())
            .ok_or_else(|| format!("k={k} cols={cols} para={para}: {h}"))
    });
}

#[test]
fn textfx_live_only_for_allowlisted_chains() {
    run("textfx", |r| {
        let b = loop {
            if let b @ Block::TextFx { .. } = block(r, 0) {
                break b;
            }
        };
        let Block::TextFx { text, effect, .. } = &b else {
            unreachable!()
        };
        let h = b.html();
        check(&h, &[])?;
        let live = h.starts_with("<li-textfx");
        let want = Block::textfx_text_ok(text) && Block::textfx_effect(effect).is_some();
        if live != want || live != b.has_island() {
            return Err(format!("live={live} want={want}: {b:?}"));
        }
        if let Some(e) = h
            .split("effect=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
        {
            let parts: Vec<String> = unesc(e).split('+').map(String::from).collect();
            if parts.len() > TEXTFX_MAX_CHAIN
                || !parts.iter().all(|p| TEXTFX_EFFECTS.contains(&p.as_str()))
            {
                return Err(format!("effect {e:?} off allowlist"));
            }
        }
        Ok(())
    });
}

#[test]
fn checker_rejects_known_bad_output() {
    for bad in [
        "<p>x</p><script>1</script>",
        "<p onclick=\"x\">a</p>",
        "<p style=\"x\">a</p>",
        "<a href=\"javascript:alert(1)\">a</a>",
        "<a href=\" JaVa&#x27;\">a</a>",
        "<img src=\"//evil.test\">",
        "<a href=\"java%73cript:x\">a</a>",
        "<p>a\"b</p>",
        "<p>a & b</p>",
        "<p><em>a</p></em>",
        "<div>",
        "<iframe src=\"https://evil.test/embed/x\"></iframe>",
        "<b>a</b>",
    ] {
        assert!(check(bad, &[EMBED_HOST]).is_err(), "checker passed {bad}");
    }
    assert!(check(
        "<p>a &amp; b</p><img src=\"/a.png\" alt=\"\" loading=\"lazy\">",
        &[]
    )
    .is_ok());
}
