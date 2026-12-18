//! `--skin F`: text/background token pairs of a skin tokens.css meet WCAG AA (4.5:1),
//! in the default block and the `[data-theme="light"]` variant (its overrides on top).
//! Pairs mirror lilith-skin's PAIRS; a pair with a missing or non-#rrggbb token is skipped.

use crate::doctor::Check;
use std::collections::BTreeMap;
use std::path::Path;

const PAIRS: &[(&str, &str)] = &[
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
const AA: f64 = 4.5;

fn block(css: &str, into: &mut BTreeMap<String, String>) {
    for line in css.lines() {
        let Some((k, v)) = line
            .trim()
            .strip_prefix("--li-")
            .and_then(|r| r.split_once(':'))
        else {
            continue;
        };
        into.insert(
            k.trim().into(),
            v.trim().trim_end_matches(';').trim().into(),
        );
    }
}

fn rgb(v: &str) -> Option<[f64; 3]> {
    let h = v.strip_prefix('#').filter(|h| h.len() == 6)?;
    let c = |i: usize| {
        u8::from_str_radix(&h[i..i + 2], 16)
            .ok()
            .map(|n| f64::from(n) / 255.0)
    };
    Some([c(0)?, c(2)?, c(4)?])
}

fn lum(c: [f64; 3]) -> f64 {
    let f = |x: f64| {
        if x <= 0.039_28 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

pub fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

pub fn contrast(skin: Option<&Path>) -> Check {
    let id = "contrast";
    let Some(p) = skin else {
        return Check::pass(id, "skipped: no --skin token file given");
    };
    let Ok(css) = std::fs::read_to_string(p) else {
        return Check::fail(
            id,
            format!("cannot read {}", p.display()),
            "pass a readable skin tokens.css to --skin",
        );
    };
    let (dark, light) = css
        .split_once("[data-theme=\"light\"]")
        .unwrap_or((&css, ""));
    let mut base = BTreeMap::new();
    block(dark, &mut base);
    let mut variants = vec![("default", base.clone())];
    if !light.is_empty() {
        block(light, &mut base);
        variants.push(("light", base));
    }
    let (mut checked, mut low) = (0, Vec::new());
    for (name, t) in &variants {
        for (fg, bg) in PAIRS {
            let (Some(a), Some(b)) = (
                t.get(*fg).and_then(|v| rgb(v)),
                t.get(*bg).and_then(|v| rgb(v)),
            ) else {
                continue;
            };
            checked += 1;
            let r = ratio(a, b);
            if r < AA {
                low.push(format!("{name} {fg}/{bg} {r:.2}:1"));
            }
        }
    }
    match (checked, low.is_empty()) {
        (0, _) => Check::fail(
            id,
            format!("no --li-* color pairs in {}", p.display()),
            "pass a skin tokens.css with #rrggbb tokens",
        ),
        (n, true) => Check::pass(id, format!("{n} token pair(s) meet AA {AA}:1")),
        (_, false) => Check::fail(
            id,
            format!("below AA {AA}:1: {}", low.join(", ")),
            "raise the contrast of these token pairs in the skin",
        ),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wcag_reference_ratios() {
        let r = super::ratio([0.0; 3], [1.0; 3]);
        assert!((r - 21.0).abs() < 1e-9);
        let grey = super::ratio([118.0 / 255.0; 3], [1.0; 3]);
        assert!(grey > 4.5 && grey < 4.6, "{grey}");
    }
}
