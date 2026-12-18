//! DS-06 site chrome from the content plugin's settings (latest revision, read live):
//! nav order and hidden links, the name and its styling, footer copy, socials, contact,
//! SEO defaults and the identity/WebSite JSON-LD. The raw settings document is part of
//! the menu key ([`super::embeds::Menu`]), so any settings save evicts every cached page.

use std::sync::Arc;

use lilith_plugin_content::site::{chrome, Settings};
use lilith_skin::render::{Chrome, Page};
use serde_json::Value;

use super::Site;

/// What every page wears from the settings; built once per request.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Dress {
    chrome: Arc<Chrome>,
    description: Option<String>,
    og_image: Option<String>,
    subscribe: bool, // OH-33 `subscribe.enabled`; off drops subscribe blocks
}

impl Dress {
    /// OH-33: the raw page blocks, with `subscribe` blocks (also inside columns) dropped
    /// unless `subscribe.enabled` is true; before lowering, so post_list indexes hold.
    pub(super) fn gate(&self, blocks: Vec<Value>) -> Vec<Value> {
        fn keep(v: &mut Value) -> bool {
            if v.get("kind").and_then(Value::as_str) == Some("subscribe") {
                return false;
            }
            let cols = v.get_mut("columns").and_then(Value::as_array_mut);
            for col in cols.into_iter().flatten().filter_map(Value::as_array_mut) {
                col.retain_mut(keep);
            }
            true
        }
        let mut blocks = blocks;
        if !self.subscribe {
            blocks.retain_mut(keep);
        }
        blocks
    }

    /// The chrome, plus the SEO defaults for a page without its own description or
    /// image (the default image only while echo is off: echo makes per-page images).
    pub(super) fn apply(&self, page: &mut Page) {
        page.chrome = self.chrome.clone();
        if page.description.trim().is_empty() {
            if let Some(d) = &self.description {
                page.description = d.clone();
            }
        }
        if page.og_image.is_none() {
            page.og_image = self.og_image.clone();
        }
    }
}

impl Site {
    /// The content settings document, latest revision ("" when none or unreadable).
    pub(super) fn settings_json(&self) -> String {
        let q = "SELECT json FROM plugin_settings_revs WHERE plugin = 'content'
                 ORDER BY rev DESC LIMIT 1";
        let row = self.store.read(|c| c.opt::<(String,)>(q, []));
        row.ok().flatten().map(|r| r.0).unwrap_or_default()
    }

    /// The dress for `json` (a settings document); `echo` = echo makes OG images;
    /// `menu` (slug, title) resolves the `nav.footer` links (OH-29).
    pub(super) fn dress(&self, json: &str, echo: bool, menu: &[(String, String)]) -> Dress {
        let s = Settings::parse(json);
        let mut chrome = chrome(&s, &self.origin, &self.name);
        chrome.footer_links = s.footer(menu.to_vec());
        chrome.head_links = super::brand::head::links(); // brand.toml [head]
        let image = s.get("seo.og_image");
        let image = image.filter(|i| i.starts_with('/') || i.starts_with("https://"));
        Dress {
            chrome: Arc::new(chrome),
            description: s.get("seo.description"),
            og_image: if echo { None } else { image },
            subscribe: serde_json::from_str::<Value>(json)
                .ok()
                .and_then(|v| v.get("subscribe")?.get("enabled")?.as_bool())
                == Some(true),
        }
    }

    /// The menu as site links: settings order and hidden applied, `/slug` hrefs.
    pub(super) fn site_nav(
        &self,
        json: &str,
        menu: Vec<(String, String)>,
    ) -> Vec<(String, String)> {
        let items = Settings::parse(json).nav(menu).into_iter();
        items.map(|(s, t)| (format!("/{s}"), t)).collect()
    }
}
