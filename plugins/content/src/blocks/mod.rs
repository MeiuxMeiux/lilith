//! Typed content blocks (C6-02): JSON data, server-rendered. Each lowers into its own [`SkinBlock`] (U3-09c); all HTML comes from the skin, so text
//! is escaped and URLs allowlisted in one place; no raw HTML. Unknown or malformed blocks render [`PLACEHOLDER`]. Embeds: `embed.rs`.
pub mod booking_form; // DS-14
pub mod coin; // DS-89
pub mod contact_form; // DS-20
mod embed;
pub mod embed_providers;
pub mod events; // DS-10
pub mod flavor_gallery; // DS-24
mod links;
mod lower;
pub mod marquee; // DD-43 phrase ribbon
pub mod mix_list;
pub mod post_list; // updates list + post page chrome
pub mod quote_card; // hourly price card
mod rich;
pub mod subscribe; // subscribe CTA -> guarded signup page
mod textfx;

pub use embed::{embed_id, facade};
use lilith_skin::render::RenderOpts;
pub use lilith_skin::render::{Block as SkinBlock, LinkItem as SkinLinkItem};
pub use links::{md_esc, Links, LinksItem};
pub use lower::{embed, embed_host, Embed};
pub use rich::{Mark, Span};
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use textfx::TextFx;

pub const MAX_DEPTH: usize = lilith_skin::render::MAX_DEPTH; // deepest `columns` nesting
pub const PLACEHOLDER: &str = "[This block cannot be shown]"; // in place of a bad block
/// An image reference (same-site upload).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Img {
    pub src: String,
    #[serde(default)]
    pub alt: String,
}

/// A labelled link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub label: String,
    pub href: String,
}

/// One content block, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContentBlock {
    RichText {
        spans: Vec<Span>,
    },
    Heading {
        level: u8,
        text: String,
    },
    Image(Img),
    Gallery {
        images: Vec<Img>,
    },
    Hero {
        title: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        cta: Option<Link>,
    },
    Cta(Link),
    Embed {
        url: String,
        #[serde(default)]
        title: String,
    },
    Code {
        #[serde(default)]
        lang: String,
        code: String,
    },
    Quote {
        text: String,
        #[serde(default)]
        cite: Option<String>,
    },
    List {
        #[serde(default)]
        ordered: bool,
        items: Vec<String>,
    },
    Columns {
        columns: Vec<Vec<Value>>, // raw blocks per column, parsed lazily, depth-capped
    },
    /// Plugin-provided island with a server-rendered fallback.
    Plugin {
        name: String,
        #[serde(default)]
        text: String,
    },
    TextFx(TextFx),             // animated heading (`blocks/textfx.rs`)
    Links(Links),               // titled link list (`blocks/links.rs`)
    MixList(mix_list::MixList), // DS-25 mix cards
    NextEvent(events::Events),  // DS-10 soonest upcoming event (`blocks/events.rs`)
    EventsList(events::Events), // DS-10 upcoming or past dates
    FlavorGallery(flavor_gallery::FlavorGallery), // DS-24 skins demo
    BookingForm(booking_form::BookingForm), // DS-14 date request form
    QuoteCard(quote_card::QuoteCard), // hourly price card with an hour slider
    Marquee {
        items: Vec<String>,
    }, // DD-43 phrase ribbon (`blocks/marquee.rs`)
    ContactForm(contact_form::ContactForm), // DS-20 contact form into a mailbox
    Coin(coin::Coin),           // DS-89 a coin's public face
    PostList(post_list::PostList), // OH-06 an area's posts (host fills at serve time)
    Subscribe(subscribe::Subscribe), // OH-08 link to the guarded signup page
}

impl ContentBlock {
    /// Parse one raw block; `None` for an unknown kind or bad shape.
    pub fn parse(v: &Value) -> Option<Self> {
        Self::deserialize(v).ok()
    }
}

/// Render settings: frame hosts allowed (exact, case-insensitive) and enabled provider ids.
#[derive(Debug, Clone, Default)]
pub struct RenderCfg {
    pub embed_hosts: Vec<String>,
    pub embed_providers: Vec<String>,
}

/// Lower a document (array of raw blocks) into skin blocks.
pub fn lower_all(doc: &[Value], cfg: &RenderCfg) -> Vec<SkinBlock> {
    doc.iter().map(|v| lower::lower(v, cfg, 0)).collect()
}

/// Render a document to HTML through the skin renderer.
pub fn render(doc: &[Value], cfg: &RenderCfg) -> String {
    let opts = RenderOpts {
        embed_hosts: cfg.embed_hosts.clone(),
    };
    lower_all(doc, cfg)
        .iter()
        .map(|b| b.html_with(&opts))
        .collect()
}
