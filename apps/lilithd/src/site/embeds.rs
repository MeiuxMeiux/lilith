//! DS-05 embeds on the site: the enabled providers come live from the content plugin's
//! settings (`embed_providers`, latest revision; owner/admin edit it in the plugin
//! settings panel). Pages lower with them, and every page response carries a kernel
//! [`FrameSrc`] listing exactly their player origins (none enabled = no frame-src).

use axum::response::Response;
use lilith_kernel::http::{FrameSrc, ScriptSrc};
use lilith_plugin_content::blocks::embed_providers::frame_origins;
use lilith_plugin_content::blocks::{mix_list::WIDGETS, SkinBlock};
use lilith_plugin_content::RenderCfg;
use serde_json::Value;

use super::Site;

/// The last (nav, echo on, content settings JSON) seen; a change evicts every cached page.
pub(super) type Menu = (Vec<(String, String)>, bool, String);
/// The nav links, the embed providers and the DS-06 dress, as `Site::nav` returns them.
pub(super) type Nav = (Vec<(String, String)>, Vec<String>, super::chrome::Dress);

/// The enabled provider ids in a content settings JSON (unknown ids are kept out later).
pub(super) fn parse(json: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let list = v.get("embed_providers").and_then(Value::as_array);
    let ids = list.into_iter().flatten().filter_map(Value::as_str);
    ids.map(str::to_string).collect()
}

/// Put the frame-src loosening for `providers` on `res` (nothing when none is known).
pub(super) fn frame(res: &mut Response, providers: &[String]) {
    if let Some(f) = FrameSrc::new(&frame_origins(providers)) {
        res.extensions_mut().insert(f);
    }
}

/// DS-25: a page whose mix list asks for the mini bar may load that provider's widget
/// script (script-src gains only its origin, on this response only).
pub(super) fn widget(res: &mut Response, blocks: &[SkinBlock]) {
    fn walk<'a>(b: &'a SkinBlock, out: &mut Vec<&'a str>) {
        match b {
            SkinBlock::Columns { columns } => columns.iter().flatten().for_each(|b| walk(b, out)),
            SkinBlock::Mixes(m) if m.bar && m.live() => {
                let ids = m.items.iter().filter_map(|i| i.provider.as_deref());
                out.extend(
                    ids.filter_map(|p| WIDGETS.iter().find(|w| w.0 == p))
                        .map(|w| w.1),
                );
            }
            _ => {}
        }
    }
    let mut origins = Vec::new();
    blocks.iter().for_each(|b| walk(b, &mut origins));
    origins.sort_unstable();
    origins.dedup();
    if let Some(s) = ScriptSrc::new(&origins) {
        res.extensions_mut().insert(s);
    }
}

impl Site {
    /// The enabled embed providers, read live (a missing or bad row = none).
    pub(super) fn embeds(&self) -> Vec<String> {
        parse(&self.settings_json())
    }

    /// The render settings for this request: the fixed hosts plus the live providers.
    pub(super) fn render_cfg(&self, providers: Vec<String>) -> RenderCfg {
        RenderCfg {
            embed_providers: providers,
            ..self.cfg.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_the_provider_list_and_nothing_else() {
        let on = parse(r#"{"embed_providers": ["soundcloud", 3, "youtube"]}"#);
        assert_eq!(on, ["soundcloud", "youtube"]);
        assert!(parse("{}").is_empty() && parse("not json").is_empty());
    }
}
