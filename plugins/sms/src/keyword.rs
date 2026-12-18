//! Carrier keywords. Matched on the whole message, case-insensitive, ignoring spaces,
//! dashes, underscores and trailing punctuation ("Stop!", " opt-out ", "UN STOP").

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    Stop,
    Start,
    Help,
}

const STOP: &[&str] = &[
    "STOP",
    "STOPALL",
    "UNSUBSCRIBE",
    "CANCEL",
    "END",
    "QUIT",
    "OPTOUT",
    "REVOKE",
];
const START: &[&str] = &["START", "UNSTOP", "YES", "SUBSCRIBE", "OPTIN", "RESUME"];
const HELP: &[&str] = &["HELP", "INFO"];

impl Keyword {
    pub fn as_str(self) -> &'static str {
        match self {
            Keyword::Stop => "STOP",
            Keyword::Start => "START",
            Keyword::Help => "HELP",
        }
    }
}

/// The keyword a message body is, if any.
pub fn classify(body: &str) -> Option<Keyword> {
    let norm: String = body
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_'))
        .flat_map(char::to_uppercase)
        .collect();
    if norm.is_empty() || norm.len() > 16 {
        return None;
    }
    [
        (STOP, Keyword::Stop),
        (START, Keyword::Start),
        (HELP, Keyword::Help),
    ]
    .into_iter()
    .find(|(words, _)| words.contains(&norm.as_str()))
    .map(|(_, k)| k)
}

/// The normalized word as stored with an opt-out revision.
pub(crate) fn word(body: &str) -> String {
    body.trim().chars().take(32).collect()
}
