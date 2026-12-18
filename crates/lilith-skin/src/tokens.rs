//! tokens.css: the custom properties of the default variant, validated.
use crate::SkinError;
use std::collections::BTreeMap;

/// Tokens every skin must define; the color ones must be #rrggbb.
const COLORS: &[&str] = &[
    "bg",
    "on-bg",
    "surface",
    "on-surface",
    "text",
    "muted",
    "on-muted",
    "accent",
    "on-accent",
    "accent-text",
    "danger",
    "on-danger",
    "ok",
    "on-ok",
    "border",
    "scrim",
];

/// First declaration of each `--li-*` property, keyed without the prefix.
/// Stops at the first non-default variant block so light overrides do not leak in.
pub fn parse(css: &str) -> Result<BTreeMap<String, String>, SkinError> {
    let head = css.split("[data-theme=\"light\"]").next().unwrap_or(css);
    let mut out = BTreeMap::new();
    for line in head.lines() {
        let Some(rest) = line.trim().strip_prefix("--li-") else {
            continue;
        };
        let Some((k, v)) = rest.split_once(':') else {
            continue;
        };
        let v = v.trim().trim_end_matches(';').trim();
        out.entry(k.trim().to_string())
            .or_insert_with(|| v.to_string());
    }
    for k in COLORS {
        let v = out
            .get(*k)
            .ok_or_else(|| SkinError::MissingToken(format!("--li-{k}")))?;
        let ok =
            v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit());
        if !ok {
            return Err(SkinError::BadColor(format!("--li-{k}")));
        }
    }
    Ok(out)
}
