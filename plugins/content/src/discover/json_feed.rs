//! JSON Feed 1.1 via serde (escaping by construction); text cleaned like the XML feeds
//! so a control character never reaches any feed.

use serde::Serialize;

use super::feeds::Scope;
use super::xml::clean;
use super::{date, Discover, Result};

#[derive(Serialize)]
struct Doc<'a> {
    version: &'static str,
    title: String,
    home_page_url: &'a str,
    feed_url: String,
    authors: [Author; 1],
    items: Vec<Item<'a>>,
}

#[derive(Serialize)]
struct Author {
    name: String,
}

#[derive(Serialize)]
struct Item<'a> {
    id: &'a str,
    url: &'a str,
    title: String,
    summary: String,
    content_text: String,
    date_published: String,
    date_modified: String,
}

impl Discover {
    /// JSON Feed 1.1.
    pub fn json_feed(&self, scope: &Scope) -> Result<String> {
        let f = self.feed(scope)?;
        let items = f
            .items
            .iter()
            .map(|i| Item {
                id: &i.url,
                url: &i.url,
                title: clean(&i.e.title),
                summary: clean(&i.summary),
                content_text: clean(&i.summary),
                date_published: date::rfc3339(i.e.published),
                date_modified: date::rfc3339(i.e.updated),
            })
            .collect();
        let d = Doc {
            version: "https://jsonfeed.org/version/1.1",
            title: clean(&f.title),
            home_page_url: &f.home,
            feed_url: self.self_url(&f.area, "feed.json"),
            authors: [Author {
                name: clean(&self.cfg().title),
            }],
            items,
        };
        let mut s = serde_json::to_string_pretty(&d).unwrap_or_else(|_| "{}".into());
        s.push('\n');
        Ok(s)
    }
}
