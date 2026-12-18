//! Content plugin wiring: Tree over the host store and clock, plus discover (feeds,
//! search, sitemap) when the site base URL parses. Tables appear on enable. Every Tree
//! lilithd builds (content's own, desk's) carries the W4-05d publish observer of the
//! one shared [`IndexQueue`] (inert until the site attaches egress).

use std::sync::Arc;

use lilith_kernel::config::Loaded;
use lilith_plugin_content::discover::{Base, Cfg, Discover};
use lilith_plugin_content::tree::system_clock;
use lilith_plugin_content::{Content, Tree};
use lilith_sdk::Plugin;
use lilith_store::Store;

use crate::site::publish::IndexQueue;

/// Site base: `https://<domain>` when configured, else the local listen address.
pub fn base_url(loaded: &Loaded, listen: &str) -> String {
    match &loaded.config.domain {
        Some(d) => format!("https://{}", d.to_ascii_lowercase()),
        None => format!("http://{}", listen.to_ascii_lowercase()),
    }
}

/// A Tree over `store` on the system clock whose publishes feed `index`.
pub fn tree(store: &Store, index: &Arc<IndexQueue>) -> Tree {
    Tree::new(store.clone(), system_clock()).with_observer(index.observer())
}

/// The content plugin over `store`.
pub fn plugin(
    store: &Store,
    loaded: &Loaded,
    listen: &str,
    index: &Arc<IndexQueue>,
) -> Arc<dyn Plugin> {
    let content = Content::new(tree(store, index));
    let url = base_url(loaded, listen);
    match Base::parse(&url) {
        Ok(base) => {
            let cfg = Cfg::new(base, &loaded.config.name);
            let d = Discover::new(store.clone(), system_clock(), cfg);
            Arc::new(content.with_discover(d))
        }
        Err(e) => {
            eprintln!("lilithd: content discover off: {e}");
            Arc::new(content)
        }
    }
}
