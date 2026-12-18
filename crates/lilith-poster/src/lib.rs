//! Posters (DS-48): a skin pack's `poster.svg` (or [`DEFAULT`]) with `{{slot}}` holes,
//! filled with text-escaped values ([`template`]) and rendered to PNG with resvg
//! ([`render`]). Fonts come only from the bytes the caller passes (the pack's), never a
//! system scan; image hrefs resolve to nothing, so a render reads no file and no network.
//! [`Posters`] caches PNGs by content hash: an edited event hashes differently and
//! re-renders, an unchanged one is served from memory.

pub mod cache;
pub mod layout;
pub mod render;
pub mod template;

pub use cache::{Posters, CAP};
pub use layout::{slots_for, Size};
pub use render::{RenderError, Renderer, MAX_PNG, MAX_SVG};
pub use template::{fill, key};

/// The built-in poster template (product-neutral, typographic, palette from slots).
pub const DEFAULT: &str = include_str!("default.svg");
