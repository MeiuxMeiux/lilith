//! W4-05 (Pheme) root files: /sitemap.xml, /rss.xml, /llms.txt, /humans.txt and
//! /robots.txt. Every listed URL comes from an sdk `Listed` (content nodes implement
//! `Metadata`); content disabled lists nothing. security.txt, IndexNow (`/{key}.txt`): siblings.

use std::sync::Arc;

use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_plugin_content::discover::xml::Xml;
use lilith_plugin_content::discover::{date, listings};
use lilith_sdk::meta::{Kind, Listed, Metadata};
use lilith_skin::render::SitemapEntry;

use super::Site;

/// Newest articles in /rss.xml.
pub const RSS_ITEMS: usize = 50;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/sitemap.xml", get(sitemap))
        .route("/rss.xml", get(rss))
        .route("/llms.txt", get(llms))
        .route("/humans.txt", get(humans))
        .route("/robots.txt", get(robots))
        .route("/.well-known/security.txt", get(super::security::serve))
}

pub(super) fn reply(kind: &'static str, body: String) -> Response {
    ([(header::CONTENT_TYPE, kind)], body).into_response()
}

/// Every listed node (none while content is off) but the curtain's teaser; a store error is a 500.
fn listed(site: &Site) -> Result<Vec<Listed>, String> {
    if !site.plugins.is_enabled("content").unwrap_or(false) {
        return Ok(Vec::new());
    }
    let read = site.store.read(|c| Ok(listings(c)));
    #[allow(unused_mut)] // only the curtain feature drops a row
    let mut rows = read
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    #[cfg(feature = "curtain")]
    if let Some(t) = crate::wire::curtain::teaser(&site.store, &site.plugins) {
        rows.retain(|l| l.canonical().trim_matches('/') != t);
    }
    Ok(rows)
}

async fn sitemap(State(site): State<Arc<Site>>) -> Response {
    let rows = match listed(&site) {
        Ok(r) => r,
        Err(e) => return crate::state::internal(e),
    };
    let entries: Vec<SitemapEntry> = rows
        .iter()
        .map(|l| SitemapEntry {
            path: l.canonical(),
            lastmod: l.lastmod().map(date::rfc3339),
        })
        .collect();
    reply(
        "application/xml; charset=utf-8",
        site.renderer.sitemap(&entries),
    )
}

async fn rss(State(site): State<Arc<Site>>) -> Response {
    let mut posts: Vec<Listed> = match listed(&site) {
        Ok(r) => r
            .into_iter()
            .filter(|l| l.kind() == Kind::Article)
            .collect(),
        Err(e) => return crate::state::internal(e),
    };
    posts.sort_by_key(|l| std::cmp::Reverse(l.published()));
    posts.truncate(RSS_ITEMS);
    let base = &site.origin;
    let mut x = Xml::new();
    x.open("rss", &[("version", "2.0")]);
    x.open("channel", &[]);
    x.leaf("title", &[], &site.name);
    x.leaf("link", &[], &format!("{base}/"));
    x.leaf("description", &[], &site.name);
    for l in &posts {
        x.open("item", &[]);
        x.leaf("title", &[], l.title());
        x.leaf("link", &[], &l.url(base));
        x.leaf("guid", &[("isPermaLink", "true")], &l.url(base));
        x.leaf("description", &[], l.description());
        if let Some(p) = l.published() {
            x.leaf("pubDate", &[], &date::rfc822(p));
        }
        x.close();
    }
    reply("application/rss+xml; charset=utf-8", x.finish())
}

/// One line of llms.txt text: no newlines, no markdown link breakers.
fn line(s: &str) -> String {
    let flat: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    flat.replace(['[', ']'], "").trim().to_string()
}

async fn llms(State(site): State<Arc<Site>>) -> Response {
    let rows = match listed(&site) {
        Ok(r) => r,
        Err(e) => return crate::state::internal(e),
    };
    let mut t = format!("# {}\n\n", line(&site.name));
    if let Some(home) = rows.iter().find(|l| l.canonical() == "/") {
        t.push_str(&format!("> {}\n\n", line(home.description())));
    }
    t.push_str("## Pages\n\n");
    for l in &rows {
        let (title, desc) = (line(l.title()), line(l.description()));
        let url = l.url(&site.origin).replace(['(', ')'], "");
        let tail = (!desc.is_empty()).then(|| format!(": {desc}"));
        t.push_str(&format!("- [{title}]({url}){}\n", tail.unwrap_or_default()));
    }
    reply("text/plain; charset=utf-8", t)
}

async fn humans(State(site): State<Arc<Site>>) -> Response {
    let rows = match listed(&site) {
        Ok(r) => r,
        Err(e) => return crate::state::internal(e),
    };
    let mut t = format!("/* SITE */\nName: {}\n", line(&site.name));
    if let Some(ms) = rows.iter().filter_map(|l| l.lastmod()).max() {
        t.push_str(&format!("Last update: {}\n", &date::rfc3339(ms)[..10]));
    }
    t.push_str("Standards: HTML, CSS, schema.org JSON-LD\nSoftware: lilith\n");
    reply("text/plain; charset=utf-8", t)
}

async fn robots(State(site): State<Arc<Site>>) -> Response {
    let t = format!(
        "User-agent: *\nDisallow: /admin\nAllow: /\n\nSitemap: {}/sitemap.xml\n",
        site.origin
    );
    reply("text/plain; charset=utf-8", t)
}
