//! Contrast solver: walk the checker's pairs, moving OKLCH lightness (hue kept, chroma
//! clamped to gamut) in 0.01 steps until each pair reaches the target; every move is listed.
use crate::derive::{DeriveError, Nudge, PAIRS};
use crate::derive_color::{from_lch, luminance, ratio, to_lch, Lch};
use std::collections::BTreeMap;

const STEP: f64 = 0.01;
const PASSES: usize = 6;

/// Working palette: the OKLCH intent and the sRGB value of each token.
#[derive(Debug, Default)]
pub struct Board {
    cells: BTreeMap<&'static str, (Lch, [u8; 3])>,
}

impl Board {
    pub fn put(&mut self, t: &'static str, p: Lch) {
        self.cells.insert(t, (p, from_lch(p)));
    }
    /// A seed colour is kept byte-exact until a nudge has to move it.
    pub fn seed(&mut self, t: &'static str, rgb: [u8; 3]) {
        self.cells.insert(t, (to_lch(rgb), rgb));
    }
    /// Whichever of `dark` / `light` contrasts more with `under`.
    pub fn put_contrasting(&mut self, t: &'static str, under: &str, dark: Lch, light: Lch) {
        let u = self.rgb(under);
        let pick = if ratio(from_lch(dark), u) >= ratio(from_lch(light), u) {
            dark
        } else {
            light
        };
        self.put(t, pick);
    }
    pub fn lch(&self, t: &str) -> Lch {
        self.cells[t].0
    }
    pub fn rgb(&self, t: &str) -> [u8; 3] {
        self.cells[t].1
    }
}

/// Move `t` one way (`up` = lighter) until it reaches `min` against `other` or hits the end.
fn walk(b: &mut Board, t: &'static str, other: &str, up: bool, min: f64) -> bool {
    let o = b.rgb(other);
    let mut p = b.lch(t);
    loop {
        if ratio(b.rgb(t), o) >= min {
            return true;
        }
        let at_end = if up { p.l >= 1.0 } else { p.l <= 0.0 };
        if at_end {
            return false;
        }
        p.l = if up {
            (p.l + STEP).min(1.0)
        } else {
            (p.l - STEP).max(0.0)
        };
        b.put(t, p);
    }
}

/// Fix one pair: move the text token away from its surface; if it runs out of room, try
/// the far side of the surface, then move the surface away too. Each move is a `Nudge`.
fn fix(b: &mut Board, fg: &'static str, bg: &'static str, min: f64, out: &mut Vec<Nudge>) -> bool {
    if ratio(b.rgb(fg), b.rgb(bg)) >= min {
        return true;
    }
    let up = luminance(b.rgb(fg)) >= luminance(b.rgb(bg));
    let start = b.lch(fg).l;
    let mut note = |b: &Board, t: &'static str, other: &'static str, from: f64| {
        let to = b.lch(t).l;
        if to != from {
            out.push(Nudge {
                token: t,
                against: other,
                from,
                to,
                target: min,
            });
        }
    };
    let ok = walk(b, fg, bg, up, min) || walk(b, fg, bg, !up, min);
    if !ok {
        let p = b.lch(fg);
        b.put(
            fg,
            Lch {
                l: if up { 1.0 } else { 0.0 },
                ..p
            },
        );
    }
    note(b, fg, bg, start);
    if ok {
        return true;
    }
    let from = b.lch(bg).l;
    let ok = walk(b, bg, fg, !up, min);
    note(b, bg, fg, from);
    ok
}

/// Repeat passes over `PAIRS` until one makes no move; a pair still failing is an error.
pub fn solve(b: &mut Board, min: f64) -> Result<Vec<Nudge>, DeriveError> {
    let mut out = Vec::new();
    for _ in 0..PASSES {
        let before = out.len();
        for (fg, bg) in PAIRS {
            fix(b, fg, bg, min, &mut out);
        }
        if out.len() == before {
            break;
        }
    }
    for (fg, bg) in PAIRS {
        if ratio(b.rgb(fg), b.rgb(bg)) < min {
            let (fg, bg) = (fg.to_string(), bg.to_string());
            return Err(DeriveError::Unsolvable { fg, bg });
        }
    }
    Ok(out)
}
