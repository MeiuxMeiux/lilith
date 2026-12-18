//! One stylesheet per skin: the pack's tokens.css (default variant on `:root` and
//! `[data-theme="dark"]`, light on `[data-theme="light"]`), then `[data-theme="auto"]`
//! taking the light block under `prefers-color-scheme: light`, then the site base layout.
//! A DIY default is the default pack's sheet with every colour token re-derived from the
//! seeds (both modes, AA). Served under content-hashed names, cached forever.

use lilith_skin::render::base_css;
use lilith_skin::{derive, DeriveError, Derived, Level, Mode as Solve, Pack};
use sha2::{Digest, Sha256};

const LIGHT: &str = "[data-theme=\"light\"]";

/// Seeds solved for dark and light at AA.
pub fn derive_both(seeds: &[String]) -> Result<(Derived, Derived), DeriveError> {
    let s: Vec<&str> = seeds.iter().map(String::as_str).collect();
    Ok((
        derive(&s, Solve::Dark, Level::Aa)?,
        derive(&s, Solve::Light, Level::Aa)?,
    ))
}

/// The body of the pack's `[data-theme="light"] { ... }` rule (not a comment mention).
fn light_body(css: &str) -> Option<&str> {
    let mut from = 0;
    while let Some(i) = css[from..].find(LIGHT) {
        let after = &css[from + i + LIGHT.len()..];
        if let Some(rest) = after.trim_start().strip_prefix('{') {
            return rest.find('}').map(|j| &rest[..j]);
        }
        from += i + LIGHT.len();
    }
    None
}

fn auto(light: &str) -> String {
    format!("@media (prefers-color-scheme: light) {{\n  [data-theme=\"auto\"] {{{light}}}\n}}\n")
}

/// A pack's full sheet. A pack without a light block shows its default variant in auto.
/// The skin's `[motion_preset]` custom properties close it (empty when it has none).
pub fn pack_css(pack: &Pack) -> String {
    let auto = light_body(&pack.css).map(auto).unwrap_or_default();
    format!("{}\n{auto}{}{}", pack.css, base_css(), pack.motion.css())
}

/// The default pack's sheet with the colour tokens derived from `seeds`.
pub fn diy_css(base: &Pack, seeds: &[String]) -> Result<String, DeriveError> {
    let (dark, light) = derive_both(seeds)?;
    let (d, l) = (dark.css(), light.css());
    Ok(format!(
        "{}\n:root, [data-theme=\"dark\"] {{\n{d}}}\n{LIGHT} {{\n{l}}}\n{}{}{}",
        base.css,
        auto(&format!("\n{l}")),
        base_css(),
        base.motion.css()
    ))
}

/// `<stem>.<sha256/16>.css`: the default pack keeps `skin`, DIY is `diy` (served under
/// `/skin/`), others `skin-<id>`.
pub fn hashed(id: &str, css: &str) -> String {
    let hash: String = Sha256::digest(css.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if id == super::DEFAULT_ID {
        format!("skin.{hash}.css")
    } else if id == super::DIY_ID {
        format!("diy.{hash}.css")
    } else {
        format!("skin-{id}.{hash}.css")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_body_skips_comment_mentions() {
        let css = "/* [data-theme=\"light\"] is below */\n:root{--li-bg:#000000;}\n\
                   [data-theme=\"light\"] {\n  --li-bg: #ffffff;\n}\n";
        assert_eq!(light_body(css).unwrap().trim(), "--li-bg: #ffffff;");
        assert!(light_body(":root{}").is_none());
    }

    #[test]
    fn every_pack_has_an_auto_block() {
        let f = super::super::fonts().unwrap();
        for id in super::super::ids() {
            let css = pack_css(&super::super::by_id(id, &f).unwrap());
            assert!(css.contains("[data-theme=\"auto\"]"), "{id}");
        }
    }

    #[test]
    fn served_sheet_carries_the_motion_preset() {
        let f = super::super::fonts().unwrap();
        let id = super::super::ids().next().unwrap();
        let mut pack = super::super::by_id(id, &f).unwrap();
        pack.motion.heading = "wipe+dust".into();
        pack.motion.stagger_ms = 90;
        let css = pack_css(&pack);
        assert!(css.contains("--li-fx-heading:\"wipe+dust\""), "pack sheet");
        assert!(css.contains("--li-stagger:90ms"), "pack sheet");
        let diy = diy_css(&pack, &["#3366cc".to_string(), "#cc8833".to_string()]).unwrap();
        assert!(diy.contains("--li-fx-heading:\"wipe+dust\""), "diy sheet");
    }
}
