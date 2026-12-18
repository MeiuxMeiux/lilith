//! RSS 2.0 and Atom 1.0 for published posts, per area or site-wide. Built only with
//! the escaping [`Xml`] writer; dates and ordering come from rows, never "now", so the
//! same content always gives the same bytes.

use super::xml::Xml;
use super::{date, doc, visible, Discover, DiscoverError, Entry, Result};

/// Which posts a feed covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Site,
    /// Posts anywhere under this visible node (by id).
    Area(String),
}

pub(super) struct Item {
    pub e: Entry,
    pub url: String,
    pub summary: String,
}

pub(super) struct Feed {
    pub title: String,
    pub home: String,
    /// Area slug path, `None` for the site feed.
    pub area: Option<String>,
    pub updated: i64,
    pub items: Vec<Item>,
}

impl Discover {
    pub(super) fn feed(&self, scope: &Scope) -> Result<Feed> {
        let cfg = self.cfg();
        self.read(|c| {
            let all = visible(c)?;
            let (title, home, area, root) = match scope {
                Scope::Site => (cfg.title.clone(), cfg.base.home(), None, None),
                Scope::Area(id) => {
                    let a = all.iter().find(|e| &e.id == id);
                    let a = a.ok_or_else(|| DiscoverError::NoArea(id.clone()))?;
                    let t = format!("{} - {}", cfg.title, a.title);
                    (t, cfg.base.page(&a.path), Some(a.path.clone()), Some(id))
                }
            };
            let mut posts: Vec<Entry> = all
                .into_iter()
                .filter(|e| e.kind == "post")
                .filter(|e| root.is_none_or(|r| e.chain.split('/').any(|x| x == r) && &e.id != r))
                .collect();
            posts.sort_by(|a, b| b.published.cmp(&a.published).then(a.id.cmp(&b.id)));
            posts.truncate(cfg.feed_items);
            let updated = posts.iter().map(|e| e.updated).max().unwrap_or(0);
            let mut items = Vec::with_capacity(posts.len());
            for e in posts {
                let (summary, _) = doc(c, &e.id)?;
                items.push(Item {
                    url: cfg.base.page(&e.path),
                    summary,
                    e,
                });
            }
            Ok(Feed {
                title,
                home,
                area,
                updated,
                items,
            })
        })
    }

    pub(super) fn self_url(&self, area: &Option<String>, file: &str) -> String {
        match area {
            None => self.cfg().base.route(file),
            Some(p) => self.cfg().base.area_route(p, file),
        }
    }

    /// RSS 2.0 (with an `atom:link rel="self"`).
    pub fn rss(&self, scope: &Scope) -> Result<String> {
        let f = self.feed(scope)?;
        let me = self.self_url(&f.area, "rss.xml");
        let mut x = Xml::new();
        x.open(
            "rss",
            &[
                ("version", "2.0"),
                ("xmlns:atom", "http://www.w3.org/2005/Atom"),
            ],
        );
        x.open("channel", &[]);
        x.leaf("title", &[], &f.title);
        x.leaf("link", &[], &f.home);
        x.leaf("description", &[], &f.title);
        x.empty(
            "atom:link",
            &[
                ("href", &me),
                ("rel", "self"),
                ("type", "application/rss+xml"),
            ],
        );
        if !f.items.is_empty() {
            x.leaf("lastBuildDate", &[], &date::rfc822(f.updated));
        }
        for i in &f.items {
            x.open("item", &[]);
            x.leaf("title", &[], &i.e.title);
            x.leaf("link", &[], &i.url);
            x.leaf("guid", &[("isPermaLink", "true")], &i.url);
            x.leaf("pubDate", &[], &date::rfc822(i.e.published));
            x.leaf("description", &[], &i.summary);
            x.close();
        }
        Ok(x.finish())
    }

    /// Atom 1.0.
    pub fn atom(&self, scope: &Scope) -> Result<String> {
        let f = self.feed(scope)?;
        let me = self.self_url(&f.area, "atom.xml");
        let mut x = Xml::new();
        x.open("feed", &[("xmlns", "http://www.w3.org/2005/Atom")]);
        x.leaf("title", &[], &f.title);
        x.leaf("id", &[], &f.home);
        x.empty("link", &[("href", &f.home)]);
        x.empty("link", &[("href", &me), ("rel", "self")]);
        x.leaf("updated", &[], &date::rfc3339(f.updated));
        x.open("author", &[]);
        x.leaf("name", &[], &self.cfg().title);
        x.close();
        for i in &f.items {
            x.open("entry", &[]);
            x.leaf("title", &[], &i.e.title);
            x.leaf("id", &[], &i.url);
            x.empty("link", &[("href", &i.url)]);
            x.leaf("published", &[], &date::rfc3339(i.e.published));
            x.leaf("updated", &[], &date::rfc3339(i.e.updated));
            x.leaf("summary", &[], &i.summary);
            x.close();
        }
        Ok(x.finish())
    }
}
