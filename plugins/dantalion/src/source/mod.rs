//! Source adapters. Every source answers the same question ([`PageReq`]): up to `limit`
//! items of one kind in one community with `after < created < before`, newest first.
//! A failing source fails only the watches that name it.

mod archive_api;
mod file;

pub use archive_api::{ArchiveApi, ArchiveSource, Fetch};
pub use file::FileSource;

use crate::item::{Kind, RawItem};

/// One page request. `before` is exclusive (`None`: from the newest); `after` is
/// exclusive too (the pass floor). Times are unix seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageReq<'a> {
    pub community: &'a str,
    pub kind: Kind,
    pub before: Option<i64>,
    pub after: i64,
    pub limit: usize,
}

impl PageReq<'_> {
    /// Whether `created` falls inside this request's window.
    pub fn admits(&self, created: i64) -> bool {
        created > self.after && self.before.is_none_or(|b| created < b)
    }
}

/// A source adapter. `Err` carries the adapter's own text (no secrets, no bodies).
pub trait Source: Send + Sync {
    /// The id a watch names (`archive`, `import`).
    fn id(&self) -> &str;
    fn page(&self, req: &PageReq<'_>) -> std::result::Result<Vec<RawItem>, String>;
}

/// Keep the items `req` admits (kind, community, window), newest first, at most `limit`.
pub fn window(mut items: Vec<RawItem>, req: &PageReq<'_>) -> Vec<RawItem> {
    items.retain(|i| {
        i.kind == req.kind
            && i.community.eq_ignore_ascii_case(req.community)
            && req.admits(i.created)
    });
    items.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
    items.truncate(req.limit);
    items
}
