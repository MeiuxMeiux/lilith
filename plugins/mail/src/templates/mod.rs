//! Mail templates (card M8-03a): skin-aware, responsive, dark- and light-safe email.
//!
//! - A template is a block tree ([`MailBlock`]) plus a declared variable schema
//!   ([`Var`]). Text uses `{{ name }}` placeholders only; nothing else is syntax.
//! - Rendering goes through lilith-skin's sandboxed minijinja (auto-escape on, fuel,
//!   in-memory loader). The generated template source holds only markup and context
//!   lookups: every literal and every value is passed as data, so it is escaped.
//! - Colors come from the active skin's tokens resolved to `#rrggbb` per theme and are
//!   written as inline CSS, because mail clients ignore stylesheets. This is email
//!   output, not admin UI: the no-inline-style UI rule does not apply here.
//! - The plain-text twin is generated from the same block tree.
//! - [`queue`]: a missing required variable never sends; the outbox row is held.

mod builtin;
mod compile;
mod layout;
mod palette;
pub mod queue;
mod source;
mod text;

pub use builtin::{builtins, RECEIPT, WELCOME};
pub use compile::{Mailer, Rendered};
pub use queue::{queue, Envelope, Queued};

use std::fmt;

/// Variable always available to every template: the product name.
pub const PRODUCT_VAR: &str = "product";
/// Longest accepted variable value, in bytes.
pub const MAX_VALUE: usize = 4096;

/// Which skin variant's colors the email is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }
}

/// One declared variable. `sample` feeds the preview (fixture product "Nocturne").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Var {
    pub name: String,
    pub required: bool,
    pub sample: String,
}

impl Var {
    pub fn new(name: &str, required: bool, sample: &str) -> Self {
        Self {
            name: name.into(),
            required,
            sample: sample.into(),
        }
    }
}

/// Email block model. No raw HTML exists; `href` must resolve to http(s) or mailto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailBlock {
    Heading(String),
    Paragraph(String),
    Button {
        label: String,
        href: String,
    },
    Divider,
    /// Small muted print (footers, "ignore this if...").
    Small(String),
}

/// A template definition: id `[a-z0-9-]+`, subject line, variables, blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub id: String,
    pub subject: String,
    pub vars: Vec<Var>,
    pub blocks: Vec<MailBlock>,
}

/// Why a template could not be built or rendered. Every variant blocks the send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    UnknownTemplate(String),
    BadDefinition { template: String, msg: String },
    UnknownVar { template: String, name: String },
    MissingVar { template: String, name: String },
    ValueTooLong { template: String, name: String },
    BadHref { template: String },
    Skin(String),
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTemplate(t) => write!(f, "unknown mail template '{t}'"),
            Self::BadDefinition { template, msg } => write!(f, "template {template}: {msg}"),
            Self::UnknownVar { template, name } => {
                write!(f, "template {template}: unknown variable '{name}'")
            }
            Self::MissingVar { template, name } => {
                write!(f, "template {template}: missing required variable '{name}'")
            }
            Self::ValueTooLong { template, name } => {
                write!(f, "template {template}: variable '{name}' is too long")
            }
            Self::BadHref { template } => {
                write!(
                    f,
                    "template {template}: button link is not http(s) or mailto"
                )
            }
            Self::Skin(m) => write!(f, "skin: {m}"),
        }
    }
}

impl std::error::Error for TemplateError {}
