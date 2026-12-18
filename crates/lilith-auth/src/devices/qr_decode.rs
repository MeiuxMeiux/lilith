//! Test-only QR reader: format BCH, unmask, zigzag read-back, Reed-Solomon check,
//! byte-mode parse. It shares only the function-pattern map with the encoder.

use super::matrix::Grid;
use super::tables::{blocks, ec_codewords, format_bits};
use super::Qr;

/// Read a symbol back the way a scanner would; panics on any inconsistency.
pub(super) fn decode(q: &Qr) -> Vec<u8> {
    let n = q.size;
    let raw: u32 = (0..15).fold(0, |a, i| {
        let (x, y) = match i {
            0..=5 => (8, i),
            6 => (8, 7),
            7 => (8, 8),
            8 => (7, 8),
            _ => (14 - i, 8),
        };
        a | (u32::from(q.get(x, y)) << i)
    });
    let mask = ((raw ^ 0x5412) >> 10) as u8 & 7;
    assert_eq!((raw ^ 0x5412) >> 13, 0, "level M");
    assert_eq!(format_bits(mask), raw, "format BCH");
    let other: u32 = (0..15).fold(0, |a, i| {
        let (x, y) = if i < 8 {
            (n - 1 - i, 8)
        } else {
            (8, n - 15 + i)
        };
        a | (u32::from(q.get(x, y)) << i)
    });
    assert_eq!(other, raw, "both format copies agree");
    let mut g = Grid::new(q.version);
    g.dark = (0..n * n).map(|k| q.get(k % n, k / n)).collect();
    g.mask(mask);
    let mut bits = Vec::new();
    let mut right = n - 1;
    loop {
        if right == 6 {
            right = 5;
        }
        for vert in 0..n {
            for j in 0..2 {
                let x = right - j;
                let y = if (right + 1) & 2 == 0 {
                    n - 1 - vert
                } else {
                    vert
                };
                if !g.func[y * n + x] {
                    bits.push(g.get(x, y));
                }
            }
        }
        if right < 2 {
            break;
        }
        right -= 2;
    }
    let words: Vec<u8> = bits
        .chunks_exact(8)
        .map(|c| c.iter().fold(0, |a, &b| (a << 1) | u8::from(b)))
        .collect();
    let (ec, lens) = blocks(q.version);
    let mut blocks_d: Vec<Vec<u8>> = vec![Vec::new(); lens.len()];
    let mut it = words.iter().copied();
    for i in 0..lens.iter().copied().max().unwrap() {
        for (b, &l) in blocks_d.iter_mut().zip(&lens) {
            if i < l {
                b.push(it.next().unwrap());
            }
        }
    }
    let mut blocks_e: Vec<Vec<u8>> = vec![Vec::new(); lens.len()];
    for _ in 0..ec {
        blocks_e.iter_mut().for_each(|b| b.push(it.next().unwrap()));
    }
    for (d, e) in blocks_d.iter().zip(&blocks_e) {
        assert_eq!(&ec_codewords(d, ec), e, "Reed-Solomon check");
    }
    let data: Vec<u8> = blocks_d.concat();
    let bit = |i: usize| usize::from((data[i / 8] >> (7 - i % 8)) & 1);
    let take = |at: usize, w: usize| (at..at + w).fold(0, |a, i| (a << 1) | bit(i));
    assert_eq!(take(0, 4), 0b0100, "byte mode");
    let cw = if q.version <= 9 { 8 } else { 16 };
    let len = take(4, cw);
    (0..len).map(|k| take(4 + cw + k * 8, 8) as u8).collect()
}
