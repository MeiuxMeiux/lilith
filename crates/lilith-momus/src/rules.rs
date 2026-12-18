//! The rule data model. Rules and thresholds live in `rules.toml` (embedded); this file
//! only parses and pre-tokenizes them. Adding a rule is a data edit, not a code edit.

use crate::scan;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The embedded rule file.
pub const RULES_TOML: &str = include_str!("rules.toml");

/// The eight rule groups, in report order.
pub const GROUPS: &[&str] = &[
    "wrapper leak",
    "stock vocabulary",
    "fiction cliche",
    "essay scaffolding",
    "contrast construction",
    "hedge stacking",
    "dash punctuation",
    "rhythm tic",
];

/// Severity class; fixes the weight of every hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Leak,
    Tell,
    Tic,
}

impl Class {
    /// leak 10, tell 3, tic 1.
    pub fn weight(self) -> u32 {
        match self {
            Class::Leak => 10,
            Class::Tell => 3,
            Class::Tic => 1,
        }
    }
}

/// How a rule matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// Any pattern (words, `*` = 1..=4 words) inside one sentence.
    Words,
    /// Any literal string, byte for byte.
    Mark,
    /// `min` or more pattern matches inside one sentence: one hit per sentence.
    Stack,
    /// `min` or more consecutive sentences of at most `max_words` words.
    Run,
}

/// One rule, with its required bad and good example.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub group: String,
    pub class: Class,
    #[serde(rename = "match")]
    pub how: How,
    #[serde(default)]
    pub patterns: Vec<String>,
    #[serde(default)]
    pub min: usize,
    #[serde(default)]
    pub max_words: usize,
    /// Kinds this rule does not apply to (e.g. sign-offs are normal in email).
    #[serde(default)]
    pub skip: Vec<String>,
    #[serde(default)]
    pub bad: String,
    #[serde(default)]
    pub good: String,
    /// `patterns` tokenized once at load.
    #[serde(skip)]
    pub tokens: Vec<Vec<String>>,
}

/// Density bounds per 1,000 words: below `clean` is clean, at or above `heavy` is heavy.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thresholds {
    pub clean: f64,
    pub heavy: f64,
}

/// A parsed rule file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSet {
    pub thresholds: BTreeMap<String, Thresholds>,
    #[serde(rename = "rule")]
    pub rules: Vec<Rule>,
}

impl RuleSet {
    /// Parse a rule file and tokenize its patterns.
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut set: RuleSet = toml::from_str(src).map_err(|e| e.to_string())?;
        for r in &mut set.rules {
            r.tokens = r.patterns.iter().map(|p| scan::pattern(p)).collect();
        }
        Ok(set)
    }
}

/// The embedded rule set, parsed once. A broken `rules.toml` fails the crate's tests.
pub fn builtin() -> &'static RuleSet {
    static SET: OnceLock<RuleSet> = OnceLock::new();
    SET.get_or_init(|| RuleSet::parse(RULES_TOML).unwrap_or_else(|e| panic!("rules.toml: {e}")))
}
