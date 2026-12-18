//! The `post_list` block: an area's posts as cards (cover, excerpt, reading time, tags)
//! with real pagination links (`?page=n`, `?tag=t&page=n`), and the post page chrome
//! (date, updated, tags, cover, prev/next, share card, Article JSON-LD, feed link).
//! The block stores only the query; the host calls [`PostList::fill`] at serve time.
//! Visibility is discover's: drafts, scheduled and archived posts never list.

pub mod query;

use lilith_skin::render::posts::{PostCard, PostList as SkinList, PostPage, MAX_POSTS};
use lilith_store::Conn;
use serde::{Deserialize, Serialize};

use crate::discover::{date::rfc3339, tags::tag_key, Base, Result};
use query::{entries, neighbours, page, post, Post};

/// Stored shape: `{"kind":"post_list","area":"updates","tag"?,"page_size"?,..}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostList {
    pub area: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u8>,
    #[serde(default = "yes")]
    pub cover: bool,
    #[serde(default = "yes")]
    pub excerpt: bool,
    #[serde(default = "yes")]
    pub reading_time: bool,
}
fn yes() -> bool {
    true
}

/// Default cards per page.
pub const PAGE_SIZE: u8 = 10;

fn href(path: &str) -> String {
    format!("/{}", path.trim_matches('/'))
}

/// A post as a skin card (site-relative links; tag links go to the area filter).
pub fn card(p: &Post, area: &str) -> PostCard {
    let at = rfc3339(p.entry.published);
    let tag = |t: &String| {
        (
            t.clone(),
            format!("{}?tag={}", href(area), t.to_lowercase()),
        )
    };
    PostCard {
        title: p.entry.title.clone(),
        href: href(&p.entry.path),
        date: at[..10].into(),
        at,
        excerpt: p.summary.clone(),
        minutes: p.minutes,
        tags: p.tags.iter().map(tag).collect(),
        cover: p.cover.clone(),
    }
}

impl PostList {
    /// Area slug path is `a-z0-9-_` segments; tag and size within bounds.
    pub fn ok(&self) -> bool {
        let area = self.area.trim_matches('/');
        let seg = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        };
        let size = self
            .page_size
            .is_none_or(|n| n > 0 && usize::from(n) <= MAX_POSTS);
        let tag = self.tag.as_deref().is_none_or(|t| tag_key(t).is_ok());
        let title = self.title.as_ref().is_none_or(|t| t.chars().count() <= 300);
        area.split('/').all(seg) && size && tag && title
    }

    fn page_href(&self, tag: Option<&str>, n: u32) -> String {
        let base = href(&self.area);
        match (tag, n) {
            (None, 1) => base,
            (None, n) => format!("{base}?page={n}"),
            (Some(t), 1) => format!("{base}?tag={t}"),
            (Some(t), n) => format!("{base}?tag={t}&page={n}"),
        }
    }

    /// The list for request page `n`; a request `tag` (from `?tag=`) narrows the
    /// block's own tag only when the block has none. A bad tag lists nothing.
    pub fn fill(&self, c: &Conn<'_>, n: u32, tag: Option<&str>, now: i64) -> Result<SkinList> {
        let tag = self.tag.as_deref().or(tag).map(|t| t.to_lowercase());
        let all = entries(c, &self.area, tag.as_deref(), now)?;
        let size = self.page_size.unwrap_or(PAGE_SIZE).into();
        let (posts, pages) = page(c, all, n, size)?;
        let area = self.area.trim_matches('/');
        Ok(SkinList {
            title: self.title.clone(),
            items: posts.iter().map(|p| card(p, area)).collect(),
            cover: self.cover,
            excerpt: self.excerpt,
            reading_time: self.reading_time,
            pages: (1..=pages)
                .map(|i| (i, self.page_href(tag.as_deref(), i)))
                .collect(),
            page: n.clamp(1, pages),
        })
    }
}

/// Post page chrome for post `id` in area `area`; `None` if it is not listed there.
/// `image` is the absolute share image (the host's OG renderer), if any.
pub fn post_page(
    c: &Conn<'_>,
    base: &Base,
    site: &str,
    area: &str,
    id: &str,
    now: i64,
    image: Option<String>,
) -> Result<Option<PostPage>> {
    let all = entries(c, area, None, now)?;
    let Some(e) = all.iter().find(|e| e.id == id).cloned() else {
        return Ok(None);
    };
    let (older, newer) = neighbours(&all, id);
    let side = |e: Option<crate::discover::Entry>| e.map(|e| (href(&e.path), e.title));
    let updated_at = rfc3339(e.updated);
    let area = area.trim_matches('/');
    let p = post(c, e)?;
    Ok(Some(PostPage {
        card: card(&p, area),
        updated: updated_at[..10].into(),
        updated_at,
        prev: side(older),
        next: side(newer),
        url: base.page(&p.entry.path),
        feed: base.area_route(area, "rss.xml"),
        image,
        site: site.into(),
    }))
}
