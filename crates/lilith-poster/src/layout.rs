//! Poster sizes and the geometry slots the default template reads. A caller passes
//! content slots (`kicker`, `headline`, `date`, `time`, `venue`, `city`, `lineup`,
//! `info`, `footer`, `qr`, colours `bg` `text` `muted` `accent`); [`slots_for`] adds
//! the size (`w`, `h`), the wrapped headline lines and every `y_*`/`qr_*` position.

use std::collections::BTreeMap;

use lilith_echo::card::wrap;

/// The sizes a poster renders at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// 1080 x 1350, the 4:5 feed post.
    Feed,
    /// 1080 x 1920, the 9:16 story.
    Story,
    /// A4 portrait at 150 dpi, 1240 x 1754 (print).
    A4,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Feed, Size::Story, Size::A4];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Feed => "feed",
            Self::Story => "story",
            Self::A4 => "a4",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|z| z.as_str() == s)
    }
    /// (width, height) in pixels.
    pub fn px(self) -> (u32, u32) {
        match self {
            Self::Feed => (1080, 1350),
            Self::Story => (1080, 1920),
            Self::A4 => (1240, 1754),
        }
    }
}

/// Headline wrap: characters per line and lines (overflow ends in "…").
const HEAD_COLS: usize = 14;
const HEAD_LINES: usize = 2;
const PAD: u32 = 96;
const QR: u32 = 220;

/// `content` plus the size, headline lines, positions and the QR path (from `qr`).
pub fn slots_for(size: Size, content: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut s = content.clone();
    let (w, h) = size.px();
    let mut put = |k: &str, v: u32| {
        s.insert(k.into(), v.to_string());
    };
    put("w", w);
    put("h", h);
    put("pad", PAD);
    let top = h * 14 / 100;
    put("y_kicker", top);
    put("y_head1", top + 150);
    put("y_head2", top + 280);
    put("y_date", top + 460);
    put("y_time", top + 540);
    put("y_venue", top + 650);
    put("y_city", top + 710);
    put("y_lineup", top + 800);
    put("y_info", h - PAD - 70);
    put("y_foot", h - PAD);
    put("qr_x", w - PAD - QR);
    put("qr_y", h - PAD - QR - 110);
    put("qr_size", QR);
    put("bar_w", w - 2 * PAD);
    let head = content.get("headline").map(String::as_str).unwrap_or("");
    let lines = wrap(head, HEAD_COLS, HEAD_LINES);
    for (i, k) in ["headline_1", "headline_2"].into_iter().enumerate() {
        s.insert(k.into(), lines.get(i).cloned().unwrap_or_default());
    }
    let qr = content.get("qr").and_then(|q| qr_path(q));
    let on = if qr.is_some() { "1" } else { "0" };
    let (side, d) = qr.unwrap_or_else(|| ("1".into(), String::new()));
    s.insert("qr_on".into(), on.into());
    s.insert("qr_side".into(), side);
    s.insert("qr_d".into(), d);
    s
}

/// The QR's viewBox side and path data (lilith-auth's encoder via echo); `None` if too long.
fn qr_path(data: &str) -> Option<(String, String)> {
    if data.is_empty() {
        return None;
    }
    let svg = lilith_echo::qr_svg(data)?;
    let side = svg
        .split("viewBox=\"0 0 ")
        .nth(1)?
        .split(' ')
        .next()?
        .to_string();
    let d = svg.split(" d=\"").nth(1)?.split('"').next()?.to_string();
    Some((side, d))
}
