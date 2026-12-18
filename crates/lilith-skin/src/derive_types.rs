//! Solver vocabulary: the closed colour token set, checker pairs, inputs, errors, output.
use std::{collections::BTreeMap, fmt};

/// The colour tokens every skin defines (tokens.rs), in a fixed order.
pub const TOKENS: &[&str] = &[
    "bg",
    "on-bg",
    "surface",
    "on-surface",
    "text",
    "muted",
    "on-muted",
    "accent",
    "on-accent",
    "accent-text",
    "danger",
    "on-danger",
    "ok",
    "on-ok",
    "border",
    "scrim",
];

/// Every (text, surface) pair the contrast checker knows (ui/kit/tokens/contrast.sh), in solve order.
pub const PAIRS: &[(&str, &str)] = &[
    ("on-bg", "bg"),
    ("on-surface", "surface"),
    ("text", "bg"),
    ("text", "surface"),
    ("muted", "bg"),
    ("muted", "surface"),
    ("accent-text", "bg"),
    ("accent-text", "surface"),
    ("danger", "bg"),
    ("ok", "bg"),
    ("on-muted", "muted"),
    ("on-accent", "accent"),
    ("on-danger", "danger"),
    ("on-ok", "ok"),
    ("text", "scrim"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Aa,
    Aaa,
}

impl Level {
    /// Minimum contrast ratio for normal text.
    pub fn min(self) -> f64 {
        match self {
            Level::Aa => 4.5,
            Level::Aaa => 7.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DeriveError {
    #[error("need 2 to 4 seed colours, got {0}")]
    SeedCount(usize),
    #[error("seed {index} '{value}' is not #rrggbb")]
    BadSeed { index: usize, value: String },
    #[error("no lightness gives {fg} on {bg} the asked contrast")]
    Unsolvable { fg: String, bg: String },
}

/// One lightness move the solver made to reach the asked contrast.
#[derive(Debug, Clone, PartialEq)]
pub struct Nudge {
    pub token: &'static str,
    pub against: &'static str,
    pub from: f64,
    pub to: f64,
    pub target: f64,
}

impl fmt::Display for Nudge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let way = if self.to > self.from {
            "lightened"
        } else {
            "darkened"
        };
        write!(
            f,
            "token {} {way} L {:.2}->{:.2} to reach {}:1 against {}",
            self.token, self.from, self.to, self.target, self.against
        )
    }
}

/// The solved palette: every token in `TOKENS` as lowercase #rrggbb, plus the nudges.
#[derive(Debug, Clone, PartialEq)]
pub struct Derived {
    pub tokens: BTreeMap<&'static str, String>,
    pub nudges: Vec<Nudge>,
}

impl Derived {
    /// `--li-*` declarations in `TOKENS` order, one per line (tokens.css body).
    pub fn css(&self) -> String {
        let mut out = String::new();
        for t in TOKENS {
            out.push_str(&format!("  --li-{t}: {};\n", self.tokens[t]));
        }
        out
    }
}
