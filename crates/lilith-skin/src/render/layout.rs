//! Layout variants (DS-07): a pack picks its header, hero and section rhythm by token in
//! skin.toml `[layout]`. Each token is a closed enum, so the page template only ever gains
//! fixed `data-li-*` attributes (never pack or user HTML); styling is [`Layout::css`].
//! The default layout is exactly [`crate::render::PAGE_TEMPLATE`], byte for byte.
use crate::render::PAGE_TEMPLATE;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Header {
    /// Name left, nav right (the shipped chrome).
    #[default]
    Bar,
    /// Name above a centred nav.
    Centered,
    /// The bar, pinned to the top while scrolling.
    Sticky,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Hero {
    /// Inside the content column.
    #[default]
    Standard,
    /// Background runs edge to edge (no horizontal overflow), content stays in the column.
    FullBleed,
    /// Two columns on wide screens, stacked on narrow ones.
    Split,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Rhythm {
    /// The browser's block spacing (the shipped look).
    #[default]
    Even,
    Tight,
    Airy,
}

/// skin.toml `[layout]`; every key optional, unknown keys and values refused.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    pub header: Header,
    pub hero: Hero,
    pub rhythm: Rhythm,
}

fn token<T: Serialize>(v: T) -> String {
    match toml::Value::try_from(v) {
        Ok(toml::Value::String(s)) => s,
        _ => String::new(),
    }
}

impl Layout {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// `(header, hero, rhythm)` as their skin.toml tokens.
    pub fn tokens(&self) -> [String; 3] {
        [token(self.header), token(self.hero), token(self.rhythm)]
    }

    /// The product `page.html` for this layout: [`PAGE_TEMPLATE`] itself when default, else
    /// the same template with the three tokens stamped on `<body>`.
    pub fn page_template(&self) -> String {
        if self.is_default() {
            return PAGE_TEMPLATE.to_string();
        }
        let [h, e, r] = self.tokens();
        let body =
            format!("<body data-li-header=\"{h}\" data-li-hero=\"{e}\" data-li-rhythm=\"{r}\">");
        PAGE_TEMPLATE.replacen("<body>", &body, 1)
    }

    /// The rules for the chosen variants ("" when default); append after the pack sheet.
    pub fn css(&self) -> String {
        super::layout_css::css(self)
    }
}
