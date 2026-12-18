//! The free default labeller: a small word list, $0 per item.

use crate::label::{Label, Labeller};
use crate::ItemRow;

/// The free default: a small word list, $0 per item.
#[derive(Debug, Default, Clone)]
pub struct Lexicon;

const GOOD: &[&str] = &[
    "good",
    "great",
    "love",
    "best",
    "excellent",
    "recommend",
    "works",
];
const BAD: &[&str] = &["bad", "worst", "hate", "broken", "awful", "scam", "avoid"];

impl Labeller for Lexicon {
    fn id(&self) -> &str {
        "lexicon"
    }
    fn model(&self) -> &str {
        "lexicon-v1"
    }
    fn label(&self, item: &ItemRow, _entity: &str) -> std::result::Result<(Label, i64), String> {
        let text = format!("{} {}", item.title, item.body).to_lowercase();
        let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
        let n = |set: &[&str]| words.iter().filter(|w| set.contains(w)).count();
        let (g, b) = (n(GOOD), n(BAD));
        let l = match g.cmp(&b) {
            std::cmp::Ordering::Greater => Label::Pos,
            std::cmp::Ordering::Less => Label::Neg,
            std::cmp::Ordering::Equal => Label::Neu,
        };
        Ok((l, 0))
    }
}
