//! lilith-skin: skin packs (skin.toml + tokens.css + templates + assets) in a
//! minijinja sandbox. Resolve order product > skin > default; switch is atomic.
mod compile;
mod derive;
mod derive_color;
mod derive_solve;
mod derive_types;
mod engine;
mod error;
mod fonts;
#[path = "render/layout.rs"]
pub mod layout;
#[path = "render/layout_css.rs"]
mod layout_css;
mod manifest;
mod pack;
pub mod render;
pub mod season;
mod season_css;
mod tokens;

pub use compile::{Compiled, FUEL, RECURSION};
pub use derive::{derive, DeriveError, Derived, Level, Mode, Nudge, PAIRS, TOKENS};
pub use derive_color::{parse_hex, ratio};
pub use engine::Engine;
pub use error::{Fallback, SkinError};
pub use fonts::FontCatalog;
pub use layout::Layout;
pub use manifest::{FontFile, Fonts, Manifest};
pub use pack::{aa_failure, load_product, Pack, Product, Skipped};
pub use pack::{LICENSE as FONT_LICENSE, MAX_FONT_BYTES, MAX_FONT_FILES, MAX_PACKS};
pub use season::{MonthDay, Season, SeasonError, SeasonLink};
