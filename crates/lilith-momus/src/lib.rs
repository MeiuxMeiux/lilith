//! Momus: prose lint. Rules are data (`rules.toml`); `lint` finds hits, `verdict` grades
//! density. Pure functions, no I/O. Momus reports only; it never rewrites text.

mod apply;
mod rules;
mod scan;

pub use rules::{builtin, Class, How, Rule, RuleSet, Thresholds, GROUPS, RULES_TOML};
use std::ops::Range;
use std::str::FromStr;

/// Density divides by at least this many words, so one tic in a ten-word comment
/// does not read as a flood.
pub const DENSITY_FLOOR: usize = 100;

/// What the text is; picks the thresholds and which rules skip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Article,
    News,
    Email,
    Comment,
    Doc,
}

impl Kind {
    pub const ALL: &'static [Kind] = &[
        Kind::Article,
        Kind::News,
        Kind::Email,
        Kind::Comment,
        Kind::Doc,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Article => "article",
            Kind::News => "news",
            Kind::Email => "email",
            Kind::Comment => "comment",
            Kind::Doc => "doc",
        }
    }
}

impl FromStr for Kind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        Kind::ALL
            .iter()
            .copied()
            .find(|k| k.name() == s)
            .ok_or_else(|| format!("unknown kind {s:?} (article, news, email, comment, doc)"))
    }
}

/// One finding: which rule, where (byte span into the input), how much it weighs.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub rule: String,
    pub group: String,
    pub span: Range<usize>,
    pub weight: u32,
}

/// Everything `lint` found. `density` is total weight per 1,000 words.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub kind: Kind,
    pub hits: Vec<Hit>,
    pub words: usize,
    pub weight: u32,
    pub density: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Clean,
    Light,
    Heavy,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Verdict::Clean => "clean",
            Verdict::Light => "light",
            Verdict::Heavy => "heavy",
        }
    }
}

/// Lint with the built-in rules.
pub fn lint(text: &str, kind: Kind) -> Report {
    lint_with(builtin(), text, kind)
}

/// Lint with a given rule set. Hits are sorted by span start, then rule id.
pub fn lint_with(set: &RuleSet, text: &str, kind: Kind) -> Report {
    let ws = scan::words(text);
    let sents = scan::sentences(&ws);
    let mut hits = Vec::new();
    for r in set
        .rules
        .iter()
        .filter(|r| !r.skip.iter().any(|s| s == kind.name()))
    {
        for span in apply::rule_spans(r, text, &ws, &sents) {
            hits.push(Hit {
                rule: r.id.clone(),
                group: r.group.clone(),
                span,
                weight: r.class.weight(),
            });
        }
    }
    hits.sort_by(|a, b| (a.span.start, &a.rule).cmp(&(b.span.start, &b.rule)));
    let weight = hits.iter().map(|h| h.weight).sum();
    let density = f64::from(weight) * 1000.0 / ws.len().max(DENSITY_FLOOR) as f64;
    Report {
        kind,
        hits,
        words: ws.len(),
        weight,
        density,
    }
}

/// Grade a report: density below `clean` is clean, at or above `heavy` is heavy.
pub fn verdict(report: &Report, t: &Thresholds) -> Verdict {
    if report.density < t.clean {
        Verdict::Clean
    } else if report.density < t.heavy {
        Verdict::Light
    } else {
        Verdict::Heavy
    }
}

/// The built-in thresholds for `kind`.
pub fn thresholds(kind: Kind) -> Thresholds {
    builtin()
        .thresholds
        .get(kind.name())
        .copied()
        .unwrap_or(Thresholds {
            clean: 3.0,
            heavy: 10.0,
        })
}
