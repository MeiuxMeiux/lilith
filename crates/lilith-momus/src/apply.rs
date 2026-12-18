//! Applies one rule to scanned text and returns the byte span of every hit.

use crate::rules::{How, Rule};
use crate::scan;
use std::ops::Range;

/// Spans for `r`: word/mark matches, whole sentences (stack), or sentence runs (run).
pub fn rule_spans(
    r: &Rule,
    text: &str,
    ws: &[scan::Word],
    sents: &[Range<usize>],
) -> Vec<Range<usize>> {
    let join = |a: usize, b: usize| ws[a].span.start..ws[b].span.end;
    match r.how {
        How::Words => r
            .tokens
            .iter()
            .flat_map(|p| scan::find(ws, p))
            .map(|(a, b)| join(a, b))
            .collect(),
        How::Mark => r
            .patterns
            .iter()
            .flat_map(|m| scan::marks(text, m))
            .collect(),
        How::Stack => sents
            .iter()
            .filter(|s| {
                let inner = &ws[s.start..s.end];
                r.tokens
                    .iter()
                    .map(|p| scan::find(inner, p).len())
                    .sum::<usize>()
                    >= r.min
            })
            .map(|s| join(s.start, s.end - 1))
            .collect(),
        How::Run => {
            let mut out = Vec::new();
            let mut run: Vec<&Range<usize>> = Vec::new();
            for s in sents.iter().chain(std::iter::once(&(0..usize::MAX))) {
                if s.len() <= r.max_words {
                    run.push(s);
                    continue;
                }
                if run.len() >= r.min.max(1) {
                    out.push(join(run[0].start, run[run.len() - 1].end - 1));
                }
                run.clear();
            }
            out
        }
    }
}
