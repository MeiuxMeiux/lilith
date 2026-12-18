//! A small QR Code encoder (ISO/IEC 18004) for device add links: byte mode, error
//! correction level M, versions 1..=20, the mask with the lowest penalty. No dependency.
//! [`Qr::svg`] renders it ([`svg`](qr_svg.rs)); tests decode it back (`qr_tests.rs`).

#[cfg(test)]
#[path = "qr_decode.rs"]
mod decode;
#[path = "qr_matrix.rs"]
mod matrix;
#[path = "qr_penalty.rs"]
mod penalty;
#[path = "qr_svg.rs"]
mod svg;
#[path = "qr_tables.rs"]
pub(crate) mod tables;
#[cfg(test)]
#[path = "qr_tests.rs"]
mod tests;

use matrix::Grid;
use penalty::penalty;
use tables::{blocks, data_capacity, ec_codewords, MAX_VERSION};

/// The data does not fit version 20-M (666 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLong;

/// An encoded symbol: `size` x `size` modules, `true` is dark. No quiet zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Qr {
    pub version: u8,
    pub mask: u8,
    pub size: usize,
    dark: Vec<bool>,
}

impl Qr {
    /// Encode `data` in byte mode at level M in the smallest version that holds it.
    pub fn encode(data: &[u8]) -> Result<Qr, TooLong> {
        let v = (1..=MAX_VERSION)
            .find(|&v| 4 + count_bits(v) + data.len() * 8 <= data_capacity(v) * 8)
            .ok_or(TooLong)?;
        let words = interleave(v, &bitstream(v, data));
        let mut g = Grid::new(v);
        g.place(&words);
        let mask = (0..8u8)
            .min_by_key(|&m| {
                g.mask(m);
                g.format(m);
                let p = penalty(&g);
                g.mask(m);
                p
            })
            .unwrap_or(0);
        g.mask(mask);
        g.format(mask);
        Ok(Qr {
            version: v,
            mask,
            size: g.n,
            dark: g.dark,
        })
    }

    /// Is module `(x, y)` dark? `x` is the column.
    pub fn get(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }
}

/// Character count indicator width for byte mode.
fn count_bits(v: u8) -> usize {
    if v <= 9 {
        8
    } else {
        16
    }
}

/// Mode, count, data, terminator, byte padding and the 0xEC/0x11 pad codewords.
fn bitstream(v: u8, data: &[u8]) -> Vec<u8> {
    let cap = data_capacity(v);
    let mut bits: Vec<bool> = Vec::with_capacity(cap * 8);
    let mut push = |val: usize, n: usize| (0..n).rev().for_each(|i| bits.push((val >> i) & 1 == 1));
    push(0b0100, 4);
    push(data.len(), count_bits(v));
    data.iter().for_each(|&b| push(usize::from(b), 8));
    let term = (cap * 8 - bits.len()).min(4);
    bits.extend(std::iter::repeat_n(false, term));
    bits.resize(bits.len().div_ceil(8) * 8, false);
    let mut out: Vec<u8> = bits
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
        .collect();
    let pads = [0xEC, 0x11];
    let mut i = 0;
    while out.len() < cap {
        out.push(pads[i % 2]);
        i += 1;
    }
    out
}

/// Split into blocks, append each block's EC codewords, interleave column-wise.
fn interleave(v: u8, data: &[u8]) -> Vec<u8> {
    let (ec, lens) = blocks(v);
    let mut at = 0;
    let parts: Vec<(&[u8], Vec<u8>)> = lens
        .iter()
        .map(|&l| {
            let d = &data[at..at + l];
            at += l;
            (d, ec_codewords(d, ec))
        })
        .collect();
    let longest = lens.iter().copied().max().unwrap_or(0);
    let mut out = Vec::with_capacity(data.len() + ec * lens.len());
    for i in 0..longest {
        out.extend(parts.iter().filter_map(|(d, _)| d.get(i)));
    }
    for i in 0..ec {
        out.extend(parts.iter().map(|(_, e)| e[i]));
    }
    out
}
