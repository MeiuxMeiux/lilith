//! Skin tokens -> explicit `#rrggbb` colors per theme, for inline email CSS.
//! Dark is the default variant (`pack.tokens`, validated by lilith-skin); light is the
//! `[data-theme="light"]` block of tokens.css, validated here the same way.

use std::collections::BTreeMap;

use lilith_skin::Pack;
use serde_json::{Map, Value};

use super::{TemplateError, Theme};

/// Tokens the email layout paints with (keys without the `--li-` prefix).
const KEYS: &[&str] = &[
    "bg",
    "surface",
    "on-surface",
    "muted",
    "accent",
    "on-accent",
    "accent-text",
    "border",
];

/// Used when a skin's body font stack holds anything beyond plain names.
const FONT_FALLBACK: &str = "system-ui, -apple-system, 'Segoe UI', sans-serif";

fn hex_ok(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// `--li-*` declarations of the light block only.
fn light_block(css: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some((_, after)) = css.split_once("[data-theme=\"light\"]") else {
        return out;
    };
    let body = after.split('}').next().unwrap_or("");
    for decl in body.split([';', '{', '\n']) {
        let Some(rest) = decl.trim().strip_prefix("--li-") else {
            continue;
        };
        if let Some((k, v)) = rest.split_once(':') {
            out.entry(k.trim().to_string())
                .or_insert_with(|| v.trim().to_string());
        }
    }
    out
}

/// Colors for `theme` as a JSON object (`on-surface` -> `on_surface`), all `#rrggbb`.
pub fn colors(pack: &Pack, theme: Theme) -> Result<Value, TemplateError> {
    let light;
    let src = match theme {
        Theme::Dark => &pack.tokens,
        Theme::Light => {
            light = light_block(&pack.css);
            &light
        }
    };
    let mut m = Map::new();
    for k in KEYS {
        let v = src.get(*k).filter(|v| hex_ok(v)).ok_or_else(|| {
            TemplateError::Skin(format!(
                "{} variant: --li-{k} must be #rrggbb",
                theme.as_str()
            ))
        })?;
        m.insert(k.replace('-', "_"), Value::from(v.to_ascii_lowercase()));
    }
    Ok(Value::Object(m))
}

/// The skin's body font stack if it is plain names, quotes, commas and spaces.
pub fn font(pack: &Pack) -> String {
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 200
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" ,'\"-".contains(&b))
    };
    match pack.tokens.get("font-body") {
        Some(f) if ok(f) => f.replace('"', "'"),
        _ => FONT_FALLBACK.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_block_reads_only_light() {
        let css = ":root{--li-bg:#000000;}\n[data-theme=\"light\"] {\n --li-bg: #FFFFFF;\n}\n";
        let m = light_block(css);
        assert_eq!(m.get("bg").map(String::as_str), Some("#FFFFFF"));
        assert!(hex_ok("#a1b2c3") && !hex_ok("red") && !hex_ok("#abc"));
    }
}
