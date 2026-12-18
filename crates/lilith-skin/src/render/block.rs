//! Typed block model (rendering in `html.rs`). Text escaped, URLs allowlisted, no raw HTML.
use super::{events::EventList, facade::Facade, links::LinkItem, mixes::MixList};
use serde::{Deserialize, Serialize};
mod inline; // Mark, Span, Img, Link
pub use inline::{Img, Link, Mark, Span};
mod marquee; // DD-43 ribbon
pub use marquee::{marquee_html, MARQUEE_MAX_ITEM, MARQUEE_MAX_ITEMS};
pub const MAX_DEPTH: usize = 4; // deepest `Columns` nesting rendered; deeper renders nothing
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph {
        text: String,
    },
    Image {
        src: String,
        alt: String,
    },
    List {
        ordered: bool,
        items: Vec<String>,
    },
    Quote {
        text: String,
        cite: Option<String>,
    },
    Cta {
        label: String,
        href: String,
    },
    /// `text` is the server-rendered fallback shown when JS is off.
    Island {
        name: String,
        text: String,
    },
    /// A paragraph of marked-up spans.
    RichText {
        spans: Vec<Span>,
    },
    /// Preformatted code; `lang` is a label only (filtered, may be dropped).
    Code {
        lang: String,
        text: String,
    },
    /// A frame for an allowlisted provider: `https://{host}/embed/{id}`. No raw URL.
    Embed {
        host: String,
        id: String,
        title: String,
    },
    Facade(Facade),    // provider player behind a click-to-load facade (`facade.rs`)
    Mixes(MixList),    // DS-25 mix cards (`mixes.rs`)
    Events(EventList), // DS-10 next event / upcoming / past (`events.rs`)
    Flavors(super::flavors::FlavorGallery), // DS-24 skins demo (`flavors.rs`)
    Booking(super::booking::BookingForm), // DS-14 request form (`booking.rs`)
    QuoteCard(super::quote::QuoteCard), // hourly price card (`quote.rs`)
    Contact(super::contact::ContactForm), // DS-20 contact form (`contact.rs`)
    Coin(super::coin::CoinBlock), // DS-89 a coin's public face (`coin.rs`)
    Posts(super::posts::PostBlock), // OH-06 updates list, post header/footer (`posts.rs`)
    Subscribe(super::subscribe::Subscribe), // OH-08 signup CTA (`subscribe.rs`)
    Gallery {
        images: Vec<Img>,
    },
    /// Side-by-side columns of blocks, nesting capped at [`MAX_DEPTH`].
    Columns {
        columns: Vec<Vec<Block>>,
    },
    Hero {
        title: String,
        text: String,
        cta: Option<Link>,
    },
    TextFx {
        text: String,
        effect: String,
        seed: Option<u32>,
        level: u8,
    },
    /// A titled link list; caps in `links.rs`, refused hrefs are dropped.
    Links {
        #[serde(default)]
        title: Option<String>,
        items: Vec<LinkItem>,
    },
    /// DD-43 a ribbon of short phrases (`block/marquee.rs`); a plain list without skin CSS.
    Marquee {
        items: Vec<String>,
    },
}

/// Render options: provider hosts an `Embed` may frame (exact, case-insensitive).
#[derive(Debug, Clone, Default)]
pub struct RenderOpts {
    pub embed_hosts: Vec<String>,
}

pub fn island_name_ok(n: &str) -> bool {
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    !n.is_empty() && n.len() <= 48 && n.bytes().all(ok)
}

impl Block {
    pub fn is_island(&self) -> bool {
        matches!(self, Block::Island { name, .. } if island_name_ok(name))
    }

    /// This block, or any block inside its columns, is a live island (or a live text_fx).
    pub fn has_island(&self) -> bool {
        match self {
            Block::Columns { columns } => columns.iter().flatten().any(Block::has_island),
            b @ Block::TextFx { .. } => b.textfx_live(),
            Block::Facade(f) => f.ok(),
            Block::Mixes(m) => m.live(),
            Block::Flavors(f) => f.ok(),
            Block::Booking(b) => b.ok(),
            Block::QuoteCard(q) => q.ok(),
            b => b.is_island(),
        }
    }

    /// HTML with no embed hosts allowed (embeds render their title only).
    pub fn html(&self) -> String {
        self.html_with(&RenderOpts::default())
    }
}
