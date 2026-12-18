//! A post cover: media variant URLs with intrinsic size and a focal point.
use serde::{Deserialize, Serialize};

use crate::render::url::{esc, safe_src};

/// A media cover: same-site variant URLs, intrinsic size, focal point in percent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Cover {
    pub src: String,
    #[serde(default)]
    pub alt: String,
    pub width: u32,
    pub height: u32,
    /// `(url, width)` for `srcset`; unsafe entries are dropped.
    #[serde(default)]
    pub srcset: Vec<(String, u32)>,
    #[serde(default = "mid")]
    pub focus: (u8, u8),
}
fn mid() -> (u8, u8) {
    (50, 50)
}

impl Cover {
    pub(super) fn html(&self, eager: bool) -> String {
        let Some(src) = safe_src(&self.src).filter(|_| self.width > 0 && self.height > 0) else {
            return String::new();
        };
        let set: Vec<String> = (self.srcset.iter())
            .filter_map(|(u, w)| safe_src(u).map(|u| format!("{} {w}w", esc(&u))))
            .collect();
        let set = match set.is_empty() {
            true => String::new(),
            false => format!(
                " srcset=\"{}\" sizes=\"(max-width: 48rem) 100vw, 48rem\"",
                set.join(", ")
            ),
        };
        let (x, y) = (self.focus.0.min(100), self.focus.1.min(100));
        let load = if eager {
            "eager\" fetchpriority=\"high"
        } else {
            "lazy"
        };
        format!(
            "<img class=\"li-post-cover\" src=\"{}\"{set} width=\"{}\" height=\"{}\" alt=\"{}\" \
             loading=\"{load}\" decoding=\"async\" style=\"object-position:{x}% {y}%\">",
            esc(&src),
            self.width,
            self.height,
            esc(&self.alt)
        )
    }
}
