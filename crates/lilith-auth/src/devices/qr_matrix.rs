//! The QR module grid: function patterns, codeword placement, masks and mask penalty.
//! Coordinates are `(x, y)`: column then row, origin top left.

use super::tables::{alignment, format_bits, size, version_bits};

pub(super) struct Grid {
    pub n: usize,
    pub dark: Vec<bool>,
    pub func: Vec<bool>,
}

impl Grid {
    /// A grid for version `v` with every function pattern drawn (format area reserved).
    pub fn new(v: u8) -> Self {
        let n = size(v);
        let mut g = Grid {
            n,
            dark: vec![false; n * n],
            func: vec![false; n * n],
        };
        for i in 0..n {
            g.set(6, i, i % 2 == 0);
            g.set(i, 6, i % 2 == 0);
        }
        for (x, y) in [(3, 3), (n - 4, 3), (3, n - 4)] {
            g.finder(x, y);
        }
        let al = alignment(v);
        let last = al.len().saturating_sub(1);
        for (i, &x) in al.iter().enumerate() {
            for (j, &y) in al.iter().enumerate() {
                let corner = (i == 0 && (j == 0 || j == last)) || (i == last && j == 0);
                if !corner {
                    g.square(x, y, 2, |d| d != 1);
                }
            }
        }
        g.format(0);
        if v >= 7 {
            let bits = version_bits(v);
            for i in 0..18 {
                let (a, b) = (n - 11 + i % 3, i / 3);
                let on = (bits >> i) & 1 == 1;
                g.set(a, b, on);
                g.set(b, a, on);
            }
        }
        g
    }

    pub fn get(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.n + x]
    }

    fn set(&mut self, x: usize, y: usize, on: bool) {
        self.dark[y * self.n + x] = on;
        self.func[y * self.n + x] = true;
    }

    fn finder(&mut self, cx: usize, cy: usize) {
        self.square(cx, cy, 4, |d| d != 2 && d != 4);
    }

    /// Draw the square of radius `r` around `(cx, cy)`; `on(d)` colours by ring distance.
    fn square(&mut self, cx: usize, cy: usize, r: isize, on: impl Fn(isize) -> bool) {
        let n = self.n as isize;
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (cx as isize + dx, cy as isize + dy);
                if (0..n).contains(&x) && (0..n).contains(&y) {
                    self.set(x as usize, y as usize, on(dx.abs().max(dy.abs())));
                }
            }
        }
    }

    /// Draw the two copies of the format bits for `mask`, plus the fixed dark module.
    pub fn format(&mut self, mask: u8) {
        let (bits, n) = (format_bits(mask), self.n);
        let bit = |i: usize| (bits >> i) & 1 == 1;
        for i in 0..6 {
            self.set(8, i, bit(i));
        }
        self.set(8, 7, bit(6));
        self.set(8, 8, bit(7));
        self.set(7, 8, bit(8));
        for i in 9..15 {
            self.set(14 - i, 8, bit(i));
        }
        for i in 0..8 {
            self.set(n - 1 - i, 8, bit(i));
        }
        for i in 8..15 {
            self.set(8, n - 15 + i, bit(i));
        }
        self.set(8, n - 8, true);
    }

    /// Place `data` bits in the two-column zigzag, skipping function modules.
    pub fn place(&mut self, data: &[u8]) {
        let (n, mut i) = (self.n, 0usize);
        let mut right = n - 1;
        while right >= 1 {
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
                    if !self.func[y * n + x] && i < data.len() * 8 {
                        self.dark[y * n + x] = (data[i >> 3] >> (7 - (i & 7))) & 1 == 1;
                        i += 1;
                    }
                }
            }
            if right < 2 {
                break;
            }
            right -= 2;
        }
    }

    /// XOR mask pattern `m` over every non-function module (applying twice undoes it).
    pub fn mask(&mut self, m: u8) {
        for y in 0..self.n {
            for x in 0..self.n {
                let flip = match m {
                    0 => (x + y) % 2 == 0,
                    1 => y % 2 == 0,
                    2 => x % 3 == 0,
                    3 => (x + y) % 3 == 0,
                    4 => (x / 3 + y / 2) % 2 == 0,
                    5 => x * y % 2 + x * y % 3 == 0,
                    6 => (x * y % 2 + x * y % 3) % 2 == 0,
                    _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
                };
                let k = y * self.n + x;
                self.dark[k] ^= flip && !self.func[k];
            }
        }
    }
}
