//! Lowering content blocks into skin blocks, and the embed allowlist decision.

use serde_json::Value;

use lilith_skin::render::posts::PostBlock;
use lilith_skin::render::{Img as SImg, Link as SLink, Mark as SMark, Span as SSpan};

use super::{
    ContentBlock as C, Img, Link, Mark, RenderCfg, SkinBlock as S, MAX_DEPTH, PLACEHOLDER,
};

/// What an embed may become.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Embed {
    /// The provider host is allowlisted.
    Allowed(String),
    /// Anything else: render a plain link.
    Link,
}

/// The lowercased host of an `https://` URL with no userinfo; else `None`.
pub fn embed_host(url: &str) -> Option<String> {
    let u = url.trim();
    let rest = u.get(..8).filter(|p| p.eq_ignore_ascii_case("https://"))?;
    let rest = &u[rest.len()..];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let auth = &rest[..end];
    if auth.is_empty() || auth.contains(['@', '\\']) || auth.chars().any(char::is_control) {
        return None;
    }
    let host = auth.rsplit_once(':').map_or(auth, |(h, _)| h);
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Decide an embed against the configured hosts and enabled providers' share hosts.
pub fn embed(url: &str, cfg: &RenderCfg) -> Embed {
    let provider = |h: &str| {
        super::embed_providers::by_host(h)
            .is_some_and(|p| cfg.embed_providers.iter().any(|e| e == p.id))
    };
    match embed_host(url) {
        Some(h) if cfg.embed_hosts.iter().any(|a| a.eq_ignore_ascii_case(&h)) || provider(&h) => {
            Embed::Allowed(h)
        }
        _ => Embed::Link,
    }
}

fn placeholder() -> S {
    S::Paragraph {
        text: PLACEHOLDER.into(),
    }
}

fn img(i: Img) -> SImg {
    SImg {
        src: i.src,
        alt: i.alt,
    }
}

fn link(l: Link) -> SLink {
    SLink {
        label: l.label,
        href: l.href,
    }
}

fn mark(m: Mark) -> SMark {
    match m {
        Mark::Bold => SMark::Bold,
        Mark::Italic => SMark::Italic,
        Mark::Underline => SMark::Underline,
        Mark::Strike => SMark::Strike,
        Mark::Code => SMark::Code,
        Mark::Link { href } => SMark::Link { href },
    }
}

/// Lower one raw block (at `depth` of column nesting); every URL is checked by the skin.
pub(super) fn lower(v: &Value, cfg: &RenderCfg, depth: usize) -> S {
    let Some(b) = C::parse(v) else {
        return placeholder();
    };
    match b {
        C::RichText { spans } => S::RichText {
            spans: spans
                .into_iter()
                .map(|s| SSpan {
                    text: s.text,
                    marks: s.marks.into_iter().map(mark).collect(),
                })
                .collect(),
        },
        C::Heading { level, text } => S::Heading { level, text },
        C::Image(i) => S::Image {
            src: i.src,
            alt: i.alt,
        },
        C::Gallery { images } => S::Gallery {
            images: images.into_iter().map(img).collect(),
        },
        C::Hero { title, text, cta } => S::Hero {
            title,
            text,
            cta: cta.map(link),
        },
        C::Cta(l) => S::Cta {
            label: l.label,
            href: l.href,
        },
        C::Embed { url, title } => super::embed::lower(url, title, cfg),
        C::Code { lang, code } => S::Code { lang, text: code },
        C::Quote { text, cite } => S::Quote { text, cite },
        C::List { ordered, items } => S::List { ordered, items },
        C::Columns { columns } if depth < MAX_DEPTH => S::Columns {
            columns: columns
                .iter()
                .map(|c| c.iter().map(|v| lower(v, cfg, depth + 1)).collect())
                .collect(),
        },
        C::Columns { .. } => placeholder(),
        C::Plugin { name, text } => S::Island { name, text },
        C::TextFx(b) => super::textfx::lower(b),
        C::Links(b) => super::links::lower(b),
        C::MixList(b) => super::mix_list::lower(b, cfg),
        C::NextEvent(b) => b.lower(true),
        C::EventsList(b) => b.lower(false),
        C::FlavorGallery(b) => super::flavor_gallery::lower(b),
        C::BookingForm(b) => super::booking_form::lower(b),
        C::QuoteCard(b) => super::quote_card::lower(b),
        C::Marquee { items } => super::marquee::lower(items),
        C::ContactForm(c) => super::contact_form::lower(c),
        C::Coin(c) => c.lower(),
        C::Subscribe(s) => super::subscribe::lower(s),
        C::PostList(_) => S::Posts(PostBlock::List(Default::default())), // host fills (post_list::fill)
    }
}
