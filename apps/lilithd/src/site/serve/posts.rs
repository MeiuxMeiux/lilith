//! OH-06 Updates on the site. A page's top-level `post_list` blocks get their area's
//! cards for the request (`?page=n`, `?tag=t`; anything else in the query is ignored);
//! the page's cache key gains the normalised query so pages never mix. A post under an
//! area gets its header (date, tags, cover) first, its footer (share card, prev/next)
//! last and Article JSON-LD in the chrome. Visibility is discover's: drafts, scheduled
//! and archived posts never list. Pages that list or are posts carry [`TAG`]; when what
//! they show changes (a new post, a neighbour) the tag is published so caches re-render.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};

use lilith_plugin_content::blocks::post_list::{post_page, PostList};
use lilith_plugin_content::blocks::{ContentBlock, SkinBlock};
use lilith_plugin_content::discover::{Base, Entry};
use lilith_skin::render::posts::PostBlock;
use lilith_skin::render::Page;
use serde_json::Value;

use super::Site;

/// Cache tag of every page that lists posts or is a post.
pub const TAG: &str = "posts";

/// Digest of what each path last showed; a change publishes [`TAG`].
static LAST: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Default::default);

fn tag_ok(t: &str) -> bool {
    (1..=64).contains(&t.len())
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `?page=n` (1 when absent or bad) and `?tag=t` (lowercased; a bad one becomes `-`,
/// which lists nothing) from a raw query.
fn ask(query: &str) -> (u32, Option<String>) {
    let mut out = (1, None);
    for (k, v) in query.split('&').filter_map(|kv| kv.split_once('=')) {
        match k {
            "page" => out.0 = v.parse().unwrap_or(1).max(1),
            "tag" => {
                out.1 = Some(v.to_ascii_lowercase())
                    .filter(|t| tag_ok(t))
                    .or(Some("-".into()))
            }
            _ => {}
        }
    }
    out
}

impl Site {
    /// Fill `page` (served from node `e` with raw `blocks`) for `query`; publishes [`TAG`]
    /// when what it shows changed since the last fill, before the caller renders.
    pub(super) fn fill_posts(&self, page: &mut Page, e: &Entry, blocks: &[Value], query: &str) {
        let lists: Vec<(usize, PostList)> = (blocks.iter().enumerate())
            .filter_map(|(i, v)| match ContentBlock::parse(v) {
                Some(ContentBlock::PostList(l)) if l.ok() => Some((i, l)),
                _ => None,
            })
            .collect();
        let area = e.path.rsplit_once('/').map(|(a, _)| a);
        let post = area.filter(|_| e.kind == "post");
        if lists.is_empty() && post.is_none() {
            return;
        }
        let now = crate::wire::now_ms();
        let (n, tag) = ask(query);
        let mut key = None;
        let _ = self.store.read(|c| {
            for (i, l) in &lists {
                let filled = l.fill(c, n, tag.as_deref(), now).unwrap_or_default();
                key.get_or_insert(match (&tag, filled.page.max(1)) {
                    (None, 1) => String::new(),
                    (None, p) => format!("?page={p}"),
                    (Some(t), 1) => format!("?tag={t}"),
                    (Some(t), p) => format!("?tag={t}&page={p}"),
                });
                if let Some(b) = page.blocks.get_mut(*i) {
                    *b = SkinBlock::Posts(PostBlock::List(filled)); // a bad request tag lists nothing
                }
            }
            let (Some(area), Ok(base)) = (post, Base::parse(&self.origin)) else {
                return Ok(());
            };
            if let Ok(Some(p)) = post_page(c, &base, &self.name, area, &e.id, now, None) {
                let p = Box::new(p);
                Arc::make_mut(&mut page.chrome).ld.push(p.article());
                page.blocks
                    .insert(0, SkinBlock::Posts(PostBlock::Head(p.clone())));
                page.blocks.push(SkinBlock::Posts(PostBlock::Foot(p)));
            }
            Ok(())
        });
        page.path += &key.unwrap_or_default();
        page.tags.push(TAG.into());
        let mut h = DefaultHasher::new();
        serde_json::to_string(&page.blocks)
            .unwrap_or_default()
            .hash(&mut h);
        let digest = h.finish();
        let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
        if last
            .insert(page.path.clone(), digest)
            .is_some_and(|d| d != digest)
        {
            self.renderer.publish(&[TAG]);
        }
    }
}
