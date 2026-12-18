//! Posts of one area from the discover visibility query (published node and ancestors
//! only), so drafts, scheduled, archived and anything under a hidden area never list.
//! Newest first; ties by id. Reading time is 200 words a minute, at least one.

use lilith_skin::render::posts::Cover;
use lilith_store::{params, Conn};

use crate::discover::{doc, tags::tag_key, visible, Entry, Result};

/// Words read per minute.
pub const WPM: usize = 200;

/// One listed post with what the cards and the post page show.
#[derive(Debug, Clone)]
pub struct Post {
    pub entry: Entry,
    pub summary: String,
    pub minutes: u32,
    pub tags: Vec<String>,
    pub cover: Option<Cover>,
}

/// Minutes to read `text`, rounded up, never zero.
pub fn minutes(text: &str) -> u32 {
    let words = text.split_whitespace().count();
    words.div_ceil(WPM).max(1) as u32
}

/// Visible posts under area path `area` (any depth), published at or before `now`,
/// newest first; `tag` keeps only posts carrying it.
pub fn entries(c: &Conn<'_>, area: &str, tag: Option<&str>, now: i64) -> Result<Vec<Entry>> {
    let key = tag.map(tag_key).transpose()?;
    let prefix = format!("{}/", area.trim_matches('/'));
    let mut out = Vec::new();
    for e in visible(c)? {
        if e.kind != "post" || !e.path.starts_with(&prefix) || e.published > now {
            continue;
        }
        if let Some(k) = &key {
            let hit: Option<(i64,)> = c.opt(
                "SELECT 1 FROM content_tags WHERE node_id = ?1 AND tag_key = ?2 AND active = 1",
                params![e.id, k],
            )?;
            if hit.is_none() {
                continue;
            }
        }
        out.push(e);
    }
    out.sort_by(|a, b| b.published.cmp(&a.published).then(a.id.cmp(&b.id)));
    Ok(out)
}

/// Full card data for one entry: summary, reading time, active tags, cover setting.
pub fn post(c: &Conn<'_>, entry: Entry) -> Result<Post> {
    let (summary, text) = doc(c, &entry.id)?;
    let tags: Vec<(String,)> = c.all(
        "SELECT tag FROM content_tags WHERE node_id = ?1 AND active = 1 ORDER BY tag_key",
        params![entry.id],
    )?;
    let cover: Option<(String,)> = c.opt(
        "SELECT value FROM content_settings
         WHERE node_id = ?1 AND key = 'cover' AND value IS NOT NULL",
        params![entry.id],
    )?;
    Ok(Post {
        minutes: minutes(&text),
        tags: tags.into_iter().map(|(t,)| t).collect(),
        cover: cover.and_then(|(v,)| serde_json::from_str(&v).ok()),
        summary,
        entry,
    })
}

/// Page `page` (1-based, clamped) of `size` posts, and the page count (at least 1).
pub fn page(c: &Conn<'_>, all: Vec<Entry>, page: u32, size: u32) -> Result<(Vec<Post>, u32)> {
    let size = size.max(1) as usize;
    let pages = all.len().div_ceil(size).max(1) as u32;
    let skip = (page.clamp(1, pages) as usize - 1) * size;
    let posts = all.into_iter().skip(skip).take(size);
    Ok((posts.map(|e| post(c, e)).collect::<Result<_>>()?, pages))
}

/// `(older, newer)` neighbours of post `id` in its area's date order.
pub fn neighbours(all: &[Entry], id: &str) -> (Option<Entry>, Option<Entry>) {
    let Some(i) = all.iter().position(|e| e.id == id) else {
        return (None, None);
    };
    let newer = i.checked_sub(1).map(|j| all[j].clone());
    (all.get(i + 1).cloned(), newer)
}
