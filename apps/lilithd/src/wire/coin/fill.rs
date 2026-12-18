//! DS-89 coin blocks on the site: a page's `coin` blocks lower face-less; here each gets
//! its coin's public face (label, short link, faces; never the key id, token or provider)
//! from the coin plugin's store. Plugin off, a hidden coin or an unknown slug = no face, so the block
//! renders nothing. Pages with a coin block carry [`TAG`]; when the shown faces change
//! that tag is published so cached pages re-render.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use lilith_kernel::plugins::Plugins;
use lilith_plugin_coin::Coins;
use lilith_skin::render::coin::{CoinBlock, CoinFace};
use lilith_skin::render::{Block, Page};
use lilith_store::{PluginStore, Store};

use super::PREFIX;

/// Cache tag of every page that shows a coin block (also the plugin id).
pub const TAG: &str = "coin";

/// Digest of the faces last served; a different one publishes [`TAG`].
static LAST: AtomicU64 = AtomicU64::new(0);

/// Fill `page`'s coin blocks; `true` when the faces changed since the last fill (the
/// caller publishes [`TAG`] before rendering). A page with no coin block is untouched.
pub fn fill_page(store: &Store, plugins: &Plugins, page: &mut Page) -> bool {
    let mut blocks = Vec::new();
    collect(&mut page.blocks, &mut blocks);
    if blocks.is_empty() {
        return false;
    }
    let svc = match plugins.is_enabled(TAG).unwrap_or(false) {
        true => PluginStore::new(store.clone(), PREFIX).ok(),
        false => None,
    }
    .map(|s| Coins::new(s, Arc::new(crate::wire::now_ms)));
    let mut h = DefaultHasher::new();
    for b in blocks {
        b.coin = svc
            .as_ref()
            .and_then(|s| s.shown(&b.slug).ok()) // DS-95: hidden = no face
            .map(|c| CoinFace {
                link: c.link(),
                label: c.label,
                front: c.front,
                back: c.back,
            });
        serde_json::to_string(&b.coin)
            .unwrap_or_default()
            .hash(&mut h);
    }
    page.tags.push(TAG.into());
    let digest = h.finish();
    LAST.swap(digest, Ordering::Relaxed) != digest
}

/// Every coin block in `blocks`, columns included.
fn collect<'a>(blocks: &'a mut [Block], out: &mut Vec<&'a mut CoinBlock>) {
    for b in blocks.iter_mut() {
        match b {
            Block::Columns { columns } => columns.iter_mut().for_each(|c| collect(c, out)),
            Block::Coin(c) => out.push(c),
            _ => {}
        }
    }
}
