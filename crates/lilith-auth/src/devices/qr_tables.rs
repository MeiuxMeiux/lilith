//! QR tables and Reed-Solomon over GF(256) (ISO/IEC 18004), error correction level M only.

/// Highest version this encoder emits (version 20-M holds 666 bytes).
pub const MAX_VERSION: u8 = 20;

/// Level M blocks per version 1..=20: (ec codewords per block, group 1 blocks, group 1
/// data codewords per block, group 2 blocks). Group 2 blocks hold one more data codeword.
const M: [(u8, u8, u8, u8); 20] = [
    (10, 1, 16, 0),
    (16, 1, 28, 0),
    (26, 1, 44, 0),
    (18, 2, 32, 0),
    (24, 2, 43, 0),
    (16, 4, 27, 0),
    (18, 4, 31, 0),
    (22, 2, 38, 2),
    (22, 3, 36, 2),
    (26, 4, 43, 1),
    (30, 1, 50, 4),
    (22, 6, 36, 2),
    (22, 8, 37, 1),
    (24, 4, 40, 5),
    (24, 5, 41, 5),
    (28, 7, 45, 3),
    (28, 10, 46, 1),
    (26, 9, 43, 4),
    (26, 3, 44, 11),
    (26, 3, 41, 13),
];

/// The block layout of version `v`: ec codewords per block and each block's data length.
pub fn blocks(v: u8) -> (usize, Vec<usize>) {
    let (ec, b1, d1, b2) = M[usize::from(v - 1)];
    let d1 = usize::from(d1);
    let mut lens = vec![d1; usize::from(b1)];
    lens.extend(std::iter::repeat_n(d1 + 1, usize::from(b2)));
    (usize::from(ec), lens)
}

/// Data codewords version `v` holds at level M.
pub fn data_capacity(v: u8) -> usize {
    blocks(v).1.iter().sum()
}

/// Side length in modules.
pub fn size(v: u8) -> usize {
    usize::from(v) * 4 + 17
}

/// Modules left for codewords once function patterns are drawn (remainder bits included).
#[cfg(test)]
pub fn raw_modules(v: u8) -> usize {
    let v = usize::from(v);
    let mut n = (16 * v + 128) * v + 64;
    if v >= 2 {
        let a = v / 7 + 2;
        n -= (25 * a - 10) * a - 55;
        if v >= 7 {
            n -= 36;
        }
    }
    n
}

/// Alignment pattern centre coordinates (both axes) for version `v`.
pub fn alignment(v: u8) -> Vec<usize> {
    if v == 1 {
        return Vec::new();
    }
    let v = usize::from(v);
    let n = v / 7 + 2;
    let step = (v * 8 + n * 3 + 5) / (n * 4 - 4) * 2;
    let mut out: Vec<usize> = (0..n - 1).map(|i| size(v as u8) - 7 - i * step).collect();
    out.push(6);
    out.reverse();
    out
}

/// Multiply in GF(2^8) modulo x^8 + x^4 + x^3 + x^2 + 1 (0x11D).
fn mul(x: u8, y: u8) -> u8 {
    let mut z: u16 = 0;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x11D);
        z ^= u16::from((y >> i) & 1) * u16::from(x);
    }
    z as u8
}

/// The generator polynomial of `degree` (leading 1 dropped), highest term first.
fn divisor(degree: usize) -> Vec<u8> {
    let mut r = vec![0u8; degree];
    r[degree - 1] = 1;
    let mut root = 1u8;
    for _ in 0..degree {
        for j in 0..degree {
            r[j] = mul(r[j], root);
            if j + 1 < degree {
                r[j] ^= r[j + 1];
            }
        }
        root = mul(root, 0x02);
    }
    r
}

/// The `degree` error correction codewords for `data`.
pub fn ec_codewords(data: &[u8], degree: usize) -> Vec<u8> {
    let div = divisor(degree);
    let mut r = vec![0u8; degree];
    for &b in data {
        let f = b ^ r[0];
        r.rotate_left(1);
        r[degree - 1] = 0;
        for (x, &d) in r.iter_mut().zip(&div) {
            *x ^= mul(d, f);
        }
    }
    r
}

/// The 15 format bits for level M (`00`) and `mask`, BCH-coded and XOR-masked.
pub fn format_bits(mask: u8) -> u32 {
    let data = u32::from(mask);
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    ((data << 10) | rem) ^ 0x5412
}

/// The 18 version bits (version 7 and up).
pub fn version_bits(v: u8) -> u32 {
    let mut rem = u32::from(v);
    for _ in 0..12 {
        rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
    }
    (u32::from(v) << 12) | rem
}
