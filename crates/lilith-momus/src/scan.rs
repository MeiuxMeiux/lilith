//! Text model: words with byte spans, sentence ids, and the three matchers rules use
//! (word patterns with `*` gaps, literal marks, per-sentence counts). Pure, std only.

use std::ops::Range;

/// Most words one `*` in a pattern may stand for.
pub const GAP_MAX: usize = 4;

/// One word: normalized text (lowercase, curly apostrophe folded), byte span, sentence.
#[derive(Debug, Clone)]
pub struct Word {
    pub norm: String,
    pub span: Range<usize>,
    pub sentence: usize,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

/// Apostrophes and hyphens join a word only between two word characters.
fn is_joiner(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '-')
}

/// Ends a sentence: `.`, `!`, `?` followed by whitespace or end, or a blank line.
fn ends_sentence(text: &str, i: usize, c: char) -> bool {
    let next = text[i + c.len_utf8()..].chars().next();
    match c {
        '.' | '!' | '?' => next.is_none_or(char::is_whitespace),
        '\n' => next == Some('\n'),
        _ => false,
    }
}

/// Split `text` into words; each carries the index of its sentence.
pub fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut sentence = 0;
    let mut start: Option<usize> = None;
    let mut pending_break = false;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (k, &(i, c)) in chars.iter().enumerate() {
        let next_is_word = chars.get(k + 1).is_some_and(|&(_, n)| is_word_char(n));
        let joins = start.is_some() && is_joiner(c) && next_is_word;
        if is_word_char(c) || joins {
            if start.is_none() {
                if pending_break && !out.is_empty() {
                    sentence += 1;
                }
                pending_break = false;
                start = Some(i);
            }
            continue;
        }
        if let Some(s) = start.take() {
            out.push(word(text, s..i, sentence));
        }
        if ends_sentence(text, i, c) {
            pending_break = true;
        }
    }
    if let Some(s) = start {
        out.push(word(text, s..text.len(), sentence));
    }
    out
}

fn word(text: &str, span: Range<usize>, sentence: usize) -> Word {
    let norm = text[span.clone()].to_lowercase().replace('\u{2019}', "'");
    Word {
        norm,
        span,
        sentence,
    }
}

/// Normalize a rule pattern into tokens (`*` kept as the gap token).
pub fn pattern(p: &str) -> Vec<String> {
    let mut out = Vec::new();
    for t in p.split_whitespace() {
        if t == "*" {
            out.push(t.to_string());
        } else {
            out.extend(words(t).into_iter().map(|w| w.norm));
        }
    }
    out
}

/// Length in words of a match of `pat` starting at `ws[0]`, inside one sentence.
fn match_at(ws: &[Word], pat: &[String], sentence: usize) -> Option<usize> {
    let Some((head, rest)) = pat.split_first() else {
        return Some(0);
    };
    if head == "*" {
        for gap in 1..=GAP_MAX.min(ws.len()) {
            if ws[gap - 1].sentence != sentence {
                break;
            }
            if let Some(n) = match_at(&ws[gap..], rest, sentence) {
                return Some(gap + n);
            }
        }
        return None;
    }
    let w = ws.first()?;
    if w.sentence != sentence || &w.norm != head {
        return None;
    }
    match_at(&ws[1..], rest, sentence).map(|n| n + 1)
}

/// Every non-overlapping match of `pat`, as (first word, last word) indices.
pub fn find(ws: &[Word], pat: &[String]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < ws.len() {
        match match_at(&ws[i..], pat, ws[i].sentence) {
            Some(n) if n > 0 => {
                out.push((i, i + n - 1));
                i += n;
            }
            _ => i += 1,
        }
    }
    out
}

/// Byte spans of every occurrence of the literal `mark`.
pub fn marks(text: &str, mark: &str) -> Vec<Range<usize>> {
    text.match_indices(mark)
        .map(|(i, m)| i..i + m.len())
        .collect()
}

/// Word index ranges of each sentence, in order.
pub fn sentences(ws: &[Word]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for (i, w) in ws.iter().enumerate() {
        match out.last_mut() {
            Some(r) if ws[r.start].sentence == w.sentence => r.end = i + 1,
            _ => out.push(i..i + 1),
        }
    }
    out
}
