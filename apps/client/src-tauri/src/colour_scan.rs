//! The raw-colour scan the renderer test runs (W6-01b): hex, colour functions and named
//! colours as CSS values, the rule scripts/rawcolor.sh applies to ui/kit components.

const FNS: [&str; 11] = [
    "rgb(",
    "rgba(",
    "hsl(",
    "hsla(",
    "hwb(",
    "lab(",
    "lch(",
    "oklab(",
    "oklch(",
    "color(",
    "color-mix(",
];
const NAMES: [&str; 24] = [
    "black", "white", "red", "green", "blue", "yellow", "orange", "purple", "pink", "gray", "grey",
    "silver", "gold", "navy", "teal", "maroon", "olive", "lime", "aqua", "fuchsia", "cyan",
    "magenta", "brown", "ivory",
];

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// Raw colour literals in `text`: hex (#rgb..#rrggbbaa), colour functions, and named
/// colours as CSS values (after a `:`), the rule scripts/rawcolor.sh applies to ui/kit.
pub(crate) fn raw_colours(text: &str, css: bool) -> Vec<String> {
    let b = text.as_bytes();
    let mut hits = vec![];
    for (i, _) in text.match_indices('#') {
        let n = b[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_hexdigit())
            .count();
        let end = b.get(i + 1 + n).copied();
        if (3..=8).contains(&n) && !end.is_some_and(word) {
            hits.push(text[i..=i + n].to_string());
        }
    }
    let lower = text.to_ascii_lowercase();
    for f in FNS {
        for (i, _) in lower.match_indices(f) {
            if i == 0 || !word(lower.as_bytes()[i - 1]) {
                hits.push(f.to_string());
            }
        }
    }
    if css {
        for decl in lower
            .split(';')
            .filter_map(|d| d.split_once(':').map(|x| x.1))
        {
            let toks = decl.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
            hits.extend(toks.filter(|t| NAMES.contains(t)).map(String::from));
        }
    }
    hits
}

#[test]
fn the_raw_colour_scan_catches_literals_and_spares_tokens() {
    let bad = "a{color:#fff;background:rgba(0,0,0,.5);border-color:red}b{fill:#a1b2c3d4}";
    assert_eq!(
        raw_colours(bad, true),
        ["#fff", "#a1b2c3d4", "rgba(", "red"]
    );
    let good = "a{color:var(--li-text);background:var(--li-red-ish)}#core{x:1}";
    assert!(raw_colours(good, true).is_empty());
    assert!(raw_colours("label(x); href=\"#signin\"", false).is_empty());
}
