//! Updates (blog) chrome: the `post_list` cards with real pagination links, and a post
//! page's header (date, updated, reading time, tags, cover) and footer (prev/next, share
//! card), plus its head extras (Article JSON-LD, feed `<link rel=alternate>`, article
//! meta). No JS. Covers carry width/height (no layout shift) and a focal point.
use serde::{Deserialize, Serialize};

use super::url::{esc, safe_href};

mod block;
mod cover;
mod page;
pub use block::PostBlock;
pub use cover::Cover;
pub use page::PostPage;

/// Most cards on one list page.
pub const MAX_POSTS: usize = 50;

/// One post as the host shaped it: `date` is `YYYY-MM-DD`, `at` RFC 3339.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PostCard {
    pub title: String,
    pub href: String,
    pub date: String,
    pub at: String,
    #[serde(default)]
    pub excerpt: String,
    #[serde(default)]
    pub minutes: u32,
    #[serde(default)]
    pub tags: Vec<(String, String)>,
    #[serde(default)]
    pub cover: Option<Cover>,
}

pub(super) fn time(at: &str, date: &str) -> String {
    format!("<time datetime=\"{}\">{}</time>", esc(at), esc(date))
}
pub(super) fn mins(m: u32) -> String {
    format!("<span class=\"li-post-read\">{} min read</span>", m.max(1))
}
pub(super) fn tags(t: &[(String, String)]) -> String {
    let li: String = (t.iter())
        .filter_map(|(label, href)| safe_href(href).map(|h| (label, h)))
        .map(|(l, h)| {
            format!(
                "<li><a href=\"{}\" rel=\"tag\">{}</a></li>",
                esc(&h),
                esc(l)
            )
        })
        .collect();
    if li.is_empty() {
        li
    } else {
        format!("<ul class=\"li-post-tags\">{li}</ul>")
    }
}
pub(super) fn link(href: &str, rel: &str, text: &str) -> String {
    let h = safe_href(href).unwrap_or_else(|| "#".into());
    format!("<a href=\"{}\" rel=\"{rel}\">{}</a>", esc(&h), esc(text))
}

/// A list page. `pages` hrefs come from the host (page 1 is the bare area URL).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PostList {
    #[serde(default)]
    pub title: Option<String>,
    pub items: Vec<PostCard>,
    #[serde(default)]
    pub cover: bool,
    #[serde(default)]
    pub excerpt: bool,
    #[serde(default)]
    pub reading_time: bool,
    /// `(page number, href)` for every page; `page` is the current one (1-based).
    #[serde(default)]
    pub pages: Vec<(u32, String)>,
    #[serde(default)]
    pub page: u32,
}

impl PostList {
    fn card(&self, c: &PostCard) -> String {
        let cover = (c.cover.as_ref())
            .filter(|_| self.cover)
            .map(|v| v.html(false))
            .unwrap_or_default();
        let ex = match self.excerpt && !c.excerpt.is_empty() {
            true => format!("<p class=\"li-post-excerpt\">{}</p>", esc(&c.excerpt)),
            false => String::new(),
        };
        let read = if self.reading_time {
            mins(c.minutes)
        } else {
            String::new()
        };
        format!(
            "<li class=\"li-post-card\" data-reveal>{cover}<h3>{}</h3><p class=\"li-post-meta\">{}{read}</p>{ex}{}</li>",
            link(&c.href, "bookmark", &c.title), time(&c.at, &c.date), tags(&c.tags)
        )
    }

    fn pager(&self) -> String {
        if self.pages.len() < 2 {
            return String::new();
        }
        let li: String = (self.pages.iter())
            .map(|(n, h)| match *n == self.page {
                true => format!("<li><span aria-current=\"page\">{n}</span></li>"),
                false if *n + 1 == self.page => {
                    format!("<li>{}</li>", link(h, "prev", &n.to_string()))
                }
                false if *n == self.page + 1 => {
                    format!("<li>{}</li>", link(h, "next", &n.to_string()))
                }
                false => format!("<li>{}</li>", link(h, "", &n.to_string())),
            })
            .collect();
        format!("<nav class=\"li-post-pager\" aria-label=\"Pages\"><ol>{li}</ol></nav>")
    }

    /// The list section; an empty page says so.
    pub fn html(&self) -> String {
        let head = (self.title.as_deref())
            .map(|t| format!("<h2>{}</h2>", esc(t)))
            .unwrap_or_default();
        let cards: String = self
            .items
            .iter()
            .take(MAX_POSTS)
            .map(|c| self.card(c))
            .collect();
        let body = match cards.is_empty() {
            true => "<p class=\"li-posts-none\">Nothing posted yet.</p>".to_string(),
            false => format!("<ol class=\"li-posts-list\">{cards}</ol>"),
        };
        format!(
            "<section class=\"li-posts\">{head}{body}{}</section>",
            self.pager()
        )
    }
}
