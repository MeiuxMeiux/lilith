//! Conventional commits -> changelog drafts. `type(scope)!: text`; kept types are
//! feat, fix and perf, plus any type marked breaking (`!` or a `BREAKING CHANGE:` /
//! `BREAKING-CHANGE:` footer). Card ids come from a card-shaped scope
//! (`feat(NOC-12): ...`) and `Card: NOC-12, NOC-13` footers.

use crate::parse::Commit;

/// Longest entry text kept (characters) and most card ids per entry.
pub const MAX_TEXT: usize = 200;
pub const MAX_CARDS: usize = 8;

/// The changelog section an entry lands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Breaking,
    Feat,
    Fix,
    Perf,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Breaking => "breaking",
            Kind::Feat => "feat",
            Kind::Fix => "fix",
            Kind::Perf => "perf",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Kind::ALL.into_iter().find(|k| k.as_str() == s)
    }
    /// Section heading.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Breaking => "Breaking changes",
            Kind::Feat => "Features",
            Kind::Fix => "Fixes",
            Kind::Perf => "Performance",
        }
    }
    /// Section order.
    pub const ALL: [Kind; 4] = [Kind::Breaking, Kind::Feat, Kind::Fix, Kind::Perf];
}

/// One entry before it is stored. `id` is the short commit hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub id: String,
    pub kind: Kind,
    pub scope: String,
    pub text: String,
    pub cards: Vec<String>,
}

/// A card id: 1-4 capitals, up to 2 digits, `-`, 1-4 digits, optional lowercase letter.
pub fn is_card(s: &str) -> bool {
    let Some((head, tail)) = s.split_once('-') else {
        return false;
    };
    let letters = head.bytes().take_while(u8::is_ascii_uppercase).count();
    let digits = &head[letters..];
    let num = tail.trim_end_matches(|c: char| c.is_ascii_lowercase());
    (1..=4).contains(&letters)
        && digits.len() <= 2
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (1..=4).contains(&num.len())
        && num.bytes().all(|b| b.is_ascii_digit())
        && tail.len() - num.len() <= 1
}

fn word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The draft for one commit, or `None` when it does not belong in a changelog.
pub fn draft(c: &Commit) -> Option<Draft> {
    let (head, text) = c.subject.split_once(": ")?;
    let (head, bang) = match head.strip_suffix('!') {
        Some(h) => (h, true),
        None => (head, false),
    };
    let (ty, scope) = match head.split_once('(') {
        Some((t, s)) => (t, s.strip_suffix(')')?),
        None => (head, ""),
    };
    if !word(ty) || !(scope.is_empty() || word(scope)) {
        return None;
    }
    let footer = |l: &str| l.starts_with("BREAKING CHANGE:") || l.starts_with("BREAKING-CHANGE:");
    let breaking = bang || c.body.lines().any(footer);
    let kind = match ty.to_ascii_lowercase().as_str() {
        _ if breaking => Kind::Breaking,
        "feat" => Kind::Feat,
        "fix" => Kind::Fix,
        "perf" => Kind::Perf,
        _ => return None,
    };
    let text: String = text.trim().chars().take(MAX_TEXT).collect();
    if text.is_empty() {
        return None;
    }
    let mut cards: Vec<String> = Vec::new();
    let found = c
        .body
        .lines()
        .filter_map(|l| l.strip_prefix("Card:"))
        .flat_map(|l| l.split(','))
        .map(str::trim);
    for id in std::iter::once(scope).chain(found).filter(|s| is_card(s)) {
        if !cards.iter().any(|k| k == id) && cards.len() < MAX_CARDS {
            cards.push(id.to_string());
        }
    }
    let scope = if is_card(scope) { "" } else { scope };
    Some(Draft {
        id: c.hash.chars().take(12).collect(),
        kind,
        scope: scope.to_string(),
        text,
        cards,
    })
}
