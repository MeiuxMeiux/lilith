//! QR mask penalty (ISO/IEC 18004 7.8.3): the encoder keeps the lowest-scoring mask.

use super::matrix::Grid;

/// ISO penalty: runs of 5+, 2x2 blocks, finder-like 1:1:3:1:1 runs, dark balance.
pub(super) fn penalty(g: &Grid) -> usize {
    let n = g.n;
    let mut p = 0;
    for horiz in [true, false] {
        for a in 0..n {
            let line: Vec<bool> = (0..n)
                .map(|b| if horiz { g.get(b, a) } else { g.get(a, b) })
                .collect();
            let mut run = 1;
            for b in 1..=n {
                if b < n && line[b] == line[b - 1] {
                    run += 1;
                    continue;
                }
                p += if run >= 5 { run - 2 } else { 0 };
                run = 1;
            }
            let pat = [true, false, true, true, true, false, true];
            for b in 0..n.saturating_sub(6) {
                if line[b..b + 7] == pat {
                    let light = |r: std::ops::Range<usize>| r.into_iter().all(|k| !line[k]);
                    let before = b >= 4 && light(b - 4..b);
                    let after = b + 11 <= n && light(b + 7..b + 11);
                    p += if before || after { 40 } else { 0 };
                }
            }
        }
    }
    for y in 0..n - 1 {
        for x in 0..n - 1 {
            let c = g.get(x, y);
            if c == g.get(x + 1, y) && c == g.get(x, y + 1) && c == g.get(x + 1, y + 1) {
                p += 3;
            }
        }
    }
    let dark = g.dark.iter().filter(|&&d| d).count();
    let total = n * n;
    p + (dark * 20)
        .abs_diff(total * 10)
        .div_ceil(total)
        .saturating_sub(1)
        * 10
}
