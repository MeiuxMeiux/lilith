//! SVG rendering: one path of dark runs in `currentColor` (the page themes it), a
//! 4-module quiet zone, crisp edges, no text, no script, no external reference.

use super::Qr;

/// The quiet zone, in modules, on every side.
pub const QUIET: usize = 4;

impl Qr {
    /// The symbol as a self-contained SVG string. The page supplies the light
    /// background behind it (a token colour), the path draws in `currentColor`.
    pub fn svg(&self) -> String {
        let side = self.size + 2 * QUIET;
        let mut d = String::new();
        for y in 0..self.size {
            let mut x = 0;
            while x < self.size {
                if !self.get(x, y) {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < self.size && self.get(x, y) {
                    x += 1;
                }
                let w = x - start;
                d.push_str(&format!("M{} {}h{w}v1h-{w}z", start + QUIET, y + QUIET));
            }
        }
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {side} {side}\" \
             shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"QR code\">\
             <path fill=\"currentColor\" d=\"{d}\"/></svg>"
        )
    }
}
