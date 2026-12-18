//! Text shaping for platforms: split long text on the best boundary, strip markup.

/// Cut `text` into parts of at most `max` characters (0 = no limit), preferring paragraph,
/// then line, then sentence, then word boundaries. Only a word longer than `max` is cut.
pub fn split(text: &str, max: usize) -> Vec<String> {
    let mut rest = text.trim().to_owned();
    let mut out = Vec::new();
    if rest.is_empty() {
        return out;
    }
    while max > 0 && rest.chars().count() > max {
        let window: String = rest.chars().take(max + 1).collect();
        let cut = boundary(&window, max);
        let head: String = rest.chars().take(cut).collect();
        out.push(head.trim().to_owned());
        rest = rest.chars().skip(cut).collect::<String>().trim().to_owned();
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

/// Character index to cut `window` at (<= max), best boundary first.
fn boundary(window: &str, max: usize) -> usize {
    for sep in ["\n\n", "\n", ". ", "! ", "? ", " "] {
        if let Some(i) = window.rfind(sep).filter(|&i| i > 0) {
            let n = window[..i + sep.len()].chars().count();
            if n <= max + 1 && n > max / 4 {
                return n.min(max);
            }
        }
    }
    max
}

/// Remove `*bold*` and `` `code` `` markers (single line, non-empty) for plain platforms.
pub fn strip_markup(s: &str) -> String {
    let mut out = s.to_owned();
    for m in ['`', '*'] {
        out = strip_pairs(&out, m);
    }
    out
}

fn strip_pairs(s: &str, m: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(a) = rest.find(m) {
        let after = &rest[a + 1..];
        match after.find(m) {
            Some(b) if b > 0 && !after[..b].contains('\n') && !after[..b].contains(m) => {
                out.push_str(&rest[..a]);
                out.push_str(&after[..b]);
                rest = &after[b + 1..];
            }
            _ => {
                out.push_str(&rest[..=a]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
