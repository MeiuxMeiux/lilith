//! DIY skin solver: 2..=4 seed colours -> every colour token of the closed set, with each
//! contrast nudge it had to make listed. Seeds: accent, neutral, then optional ok, danger.
use crate::derive_color::{parse_hex, to_hex, to_lch, Lch};
use crate::derive_solve::{solve, Board};
pub use crate::derive_types::{DeriveError, Derived, Level, Mode, Nudge, PAIRS, TOKENS};

fn lch(l: f64, c: f64, h: f64) -> Lch {
    Lch { l, c, h }
}

/// Solve a palette. Bad input is a typed error; the result meets `level` on every `PAIRS` entry.
pub fn derive(seeds: &[&str], mode: Mode, level: Level) -> Result<Derived, DeriveError> {
    if !(2..=4).contains(&seeds.len()) {
        return Err(DeriveError::SeedCount(seeds.len()));
    }
    let mut rgb = Vec::new();
    for (index, s) in seeds.iter().enumerate() {
        let bad = || DeriveError::BadSeed {
            index,
            value: s.chars().take(16).collect(),
        };
        rgb.push(parse_hex(s.trim()).ok_or_else(bad)?);
    }
    let (accent, n) = (rgb[0], to_lch(rgb[1]));
    let (nc, ac) = (n.c.min(0.025), to_lch(accent));
    let dark = mode == Mode::Dark;
    let pick = |d: f64, l: f64| if dark { d } else { l };
    let mut b = Board::default();
    b.put("bg", lch(pick(0.18, 0.985), nc, n.h));
    b.put("surface", lch(pick(0.23, 0.955), nc, n.h));
    b.put("border", lch(pick(0.38, 0.85), nc, n.h));
    // Image overlay under card text: a step past bg, away from text (li-card-bg).
    b.put("scrim", lch(pick(0.12, 0.995), nc, n.h));
    b.put("text", lch(pick(0.93, 0.22), nc.min(0.012), n.h));
    b.put("on-bg", lch(pick(0.95, 0.18), nc.min(0.012), n.h));
    b.put("on-surface", lch(pick(0.95, 0.18), nc.min(0.012), n.h));
    b.put("muted", lch(pick(0.72, 0.48), nc.min(0.02), n.h));
    b.put("on-muted", lch(pick(0.18, 0.985), nc, n.h));
    b.seed("accent", accent);
    b.seed("accent-text", accent);
    match rgb.get(2) {
        Some(s) => b.seed("ok", *s),
        None => b.put("ok", lch(pick(0.75, 0.5), 0.14, 150.0)),
    }
    match rgb.get(3) {
        Some(s) => b.seed("danger", *s),
        None => b.put("danger", lch(pick(0.7, 0.52), 0.17, 25.0)),
    }
    for (on, under) in [
        ("on-accent", "accent"),
        ("on-ok", "ok"),
        ("on-danger", "danger"),
    ] {
        let u = if on == "on-accent" { ac } else { b.lch(under) };
        let (c, h) = (u.c.min(0.02), u.h);
        b.put_contrasting(on, under, lch(0.16, c, h), lch(0.985, c.min(0.01), h));
    }
    let nudges = solve(&mut b, level.min())?;
    let tokens = TOKENS.iter().map(|t| (*t, to_hex(b.rgb(t)))).collect();
    Ok(Derived { tokens, nudges })
}
