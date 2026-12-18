//! Drawn signatures. Accepted: SVG path data with only move/line commands, absolute or
//! relative (`M x y L x y`, or the pad's compact `M12 30l3 1 4 0`), at most
//! [`MAX_PATH`] bytes and [`MAX_POINTS`] points, every point inside a 4000 x 4000 canvas.
//! An empty path means "typed name only". Curves, arcs and anything else are refused.
//! [`fit`] scales the strokes into the 400 x 150 signature box as absolute `M`/`L` data.

use crate::model::{Error, Result, MAX_PATH};

pub const MAX_POINTS: usize = 4_000;
const CANVAS: f32 = 4_000.0;
const BOX: (f32, f32) = (400.0, 150.0);

/// Strokes of absolute points.
pub type Strokes = Vec<Vec<(f32, f32)>>;

fn bad() -> Error {
    Error::Invalid("bad_signature")
}

/// Split path data into command letters and numbers.
fn tokens(d: &str) -> Result<Vec<Tok>> {
    let (mut out, mut num) = (Vec::new(), String::new());
    let flush = |num: &mut String, out: &mut Vec<Tok>| -> Result<()> {
        if !num.is_empty() {
            let v: f32 = num.parse().map_err(|_| bad())?;
            if !v.is_finite() {
                return Err(bad());
            }
            out.push(Tok::N(v));
            num.clear();
        }
        Ok(())
    };
    for ch in d.chars() {
        match ch {
            'M' | 'm' | 'L' | 'l' => {
                flush(&mut num, &mut out)?;
                out.push(Tok::C(ch));
            }
            '-' | '+' => {
                flush(&mut num, &mut out)?;
                num.push(ch);
            }
            '0'..='9' | '.' => num.push(ch),
            ' ' | ',' | '\n' | '\t' | '\r' => flush(&mut num, &mut out)?,
            _ => return Err(bad()),
        }
    }
    flush(&mut num, &mut out)?;
    Ok(out)
}

#[derive(Clone, Copy)]
enum Tok {
    C(char),
    N(f32),
}

/// Parse path data into absolute strokes (empty data = no strokes).
pub fn parse(d: &str) -> Result<Strokes> {
    if d.len() > MAX_PATH {
        return Err(bad());
    }
    let toks = tokens(d)?;
    let (mut strokes, mut cmd, mut at, mut i, mut points): (
        Strokes,
        char,
        (f32, f32),
        usize,
        usize,
    ) = (Vec::new(), ' ', (0.0, 0.0), 0, 0);
    while i < toks.len() {
        if let Tok::C(c) = toks[i] {
            cmd = c;
            i += 1;
            continue;
        }
        let (Some(Tok::N(x)), Some(Tok::N(y))) = (toks.get(i).copied(), toks.get(i + 1).copied())
        else {
            return Err(bad());
        };
        i += 2;
        let rel = cmd.is_ascii_lowercase();
        let p = if rel { (at.0 + x, at.1 + y) } else { (x, y) };
        let inside = (0.0..=CANVAS).contains(&p.0) && (0.0..=CANVAS).contains(&p.1);
        points += 1;
        if !inside || points > MAX_POINTS {
            return Err(bad());
        }
        match cmd {
            'M' | 'm' => {
                strokes.push(vec![p]);
                cmd = if rel { 'l' } else { 'L' }; // SVG: later pairs after a move are lines
            }
            'L' | 'l' => strokes.last_mut().ok_or_else(bad)?.push(p),
            _ => return Err(bad()),
        }
        at = p;
    }
    if !d.trim().is_empty() && strokes.is_empty() {
        return Err(bad());
    }
    Ok(strokes)
}

/// The strokes scaled (aspect kept) into the 400 x 150 box, as absolute `M`/`L` data.
pub fn fit(strokes: &Strokes) -> String {
    let all = strokes.iter().flatten();
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for &(x, y) in all {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    if strokes.is_empty() {
        return String::new();
    }
    let (w, h) = ((hi.0 - lo.0).max(1.0), (hi.1 - lo.1).max(1.0));
    let k = ((BOX.0 - 20.0) / w).min((BOX.1 - 20.0) / h).min(1.0);
    let mut out = String::new();
    for s in strokes {
        for (j, &(x, y)) in s.iter().enumerate() {
            let op = if j == 0 { "M" } else { "L" };
            let (fx, fy) = (10.0 + (x - lo.0) * k, 10.0 + (y - lo.1) * k);
            out.push_str(&format!("{op} {fx:.1} {fy:.1} "));
        }
        if s.len() == 1 {
            let (x, y) = (10.0 + (s[0].0 - lo.0) * k, 10.0 + (s[0].1 - lo.1) * k);
            out.push_str(&format!("L {x:.1} {y:.1} "));
        }
    }
    out.trim_end().to_string()
}
