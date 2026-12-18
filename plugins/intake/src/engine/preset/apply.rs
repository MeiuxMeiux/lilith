//! Applying presets: resolve a product file, list its one-tap alternatives, switch.

use super::{bad, check_rules, find, Choice, Product, Resolved};
use crate::engine::rules::Rules;
use crate::engine::Result;

/// The product file (TOML text) resolved against its preset.
pub fn resolve(product_toml: &str) -> Result<Resolved> {
    let p: Product = toml::from_str(product_toml).map_err(|e| bad(format!("booking: {e}")))?;
    resolve_product(&p)
}

/// A parsed product file resolved against its preset.
pub fn resolve_product(p: &Product) -> Result<Resolved> {
    let base = find(&p.preset)?;
    let rules = base.rules.merge(&p.rules);
    check_rules(base.mode, &rules)?;
    Ok(Resolved {
        sentence: render(&base.sentence, &rules)?,
        id: base.id,
        mode: base.mode,
        title: base.title,
        rules,
    })
}

/// What switching to `to` would keep: the carried keys of the current product.
fn moved(current: &Product, to: &str) -> Product {
    let cur = find(&current.preset)
        .map(|b| b.rules.merge(&current.rules))
        .unwrap_or_else(|_| current.rules.clone());
    Product {
        preset: to.to_string(),
        rules: cur.carried(),
    }
}

/// "Other ways to set this up": each alternative as it would read for this product.
pub fn alternatives(current: &Product) -> Result<Vec<Choice>> {
    let base = find(&current.preset)?;
    base.alternatives
        .iter()
        .map(|a| {
            let r = resolve_product(&moved(current, &a.preset))?;
            Ok(Choice {
                id: r.id,
                title: r.title,
                sentence: r.sentence,
                why: a.why.clone(),
            })
        })
        .collect()
}

/// One tap: the new product file. Only a listed alternative; carried keys survive.
pub fn switch(current: &Product, to: &str) -> Result<Product> {
    let base = find(&current.preset)?;
    if !base.alternatives.iter().any(|a| a.preset == to) {
        return Err(bad(format!("{to} is not an alternative of {}", base.id)));
    }
    let next = moved(current, to);
    resolve_product(&next)?;
    Ok(next)
}

/// Fill `{key}` placeholders; an unknown or unset key is an error, never left showing.
pub fn render(sentence: &str, r: &Rules) -> Result<String> {
    let mut out = String::new();
    let mut rest = sentence;
    while let Some(a) = rest.find('{') {
        let b = rest[a..]
            .find('}')
            .ok_or_else(|| bad("unclosed {".into()))?
            + a;
        let key = &rest[a + 1..b];
        let v = r
            .human(key)
            .ok_or_else(|| bad(format!("sentence needs {key}")))?;
        out.push_str(&rest[..a]);
        out.push_str(&v);
        rest = &rest[b + 1..];
    }
    out.push_str(rest);
    Ok(out)
}
