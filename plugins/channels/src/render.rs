//! Capability degradation: a platform-neutral [`Reply`] becomes the messages one platform
//! can show, from its [`Caps`] only. Choices become buttons or a numbered list, pictures
//! become attachments or link lines, markup is kept or stripped, long text is split.
//! Pure: no I/O, no clock.

use serde::{Deserialize, Serialize};

use crate::contract::{Attachment, Caps, Outbound, Peer};
pub use crate::menu::{pick, Menu};
use crate::split::{split, strip_markup};

/// Most choices one message lists by default; more go behind "0. More".
pub const PAGE_SIZE: usize = 9;
/// Line after a numbered list when the reply sets none.
pub const DEFAULT_HINT: &str = "Reply with a number.";

/// A picture by media key, with a public URL for platforms without attachments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Image {
    pub media_key: String,
    pub mime: String,
    pub url: String,
}

/// What the product wants to say, independent of platform.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    pub text: String,
    pub choices: Vec<String>,
    /// 0-based page of `choices`.
    pub page: usize,
    /// Choices per page; 0 = [`PAGE_SIZE`].
    pub size: usize,
    pub hint: String,
    pub images: Vec<Image>,
}

/// The messages for `to` (in order, idem keys empty) and the menu they offer.
pub fn render(r: &Reply, caps: Caps, to: &Peer) -> (Vec<Outbound>, Menu) {
    let size = if r.size == 0 { PAGE_SIZE } else { r.size };
    let start = r.page.saturating_mul(size);
    let (page, menu) = match r.choices.get(start..) {
        Some(rest) if !rest.is_empty() => {
            let n = rest.len().min(size);
            let more = rest.len() > n;
            (
                &rest[..n],
                Menu {
                    offset: start,
                    count: n,
                    more,
                },
            )
        }
        _ => (&[][..], Menu::default()),
    };
    let mut text = if caps.markup {
        r.text.clone()
    } else {
        strip_markup(&r.text)
    };
    let mut buttons = Vec::new();
    if caps.buttons {
        buttons.extend(page.iter().cloned());
        if menu.more {
            buttons.push("More".to_owned());
        }
    } else if !page.is_empty() {
        let mut list: Vec<String> = page
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{}. {c}", i + 1))
            .collect();
        if menu.more {
            list.push("0. More".into());
        }
        list.push(if r.hint.is_empty() {
            DEFAULT_HINT.into()
        } else {
            r.hint.clone()
        });
        text = join(&text, &list.join("\n"));
    }
    let mut atts = Vec::new();
    if caps.attachments {
        atts.extend(r.images.iter().map(|i| Attachment {
            media_key: i.media_key.clone(),
            mime: i.mime.clone(),
        }));
    } else if !r.images.is_empty() {
        let links: Vec<String> = r
            .images
            .iter()
            .map(|i| format!("Picture: {}", i.url))
            .collect();
        text = join(&text, &links.join("\n"));
    }
    let mut parts = split(&text, caps.max_text);
    if parts.is_empty() {
        parts.push(String::new());
    }
    let last = parts.len() - 1;
    let out = parts
        .into_iter()
        .enumerate()
        .map(|(i, text)| Outbound {
            to: to.clone(),
            text,
            attachments: if i == 0 {
                std::mem::take(&mut atts)
            } else {
                Vec::new()
            },
            buttons: if i == last {
                std::mem::take(&mut buttons)
            } else {
                Vec::new()
            },
            idem_key: String::new(),
        })
        .collect();
    (out, menu)
}

fn join(a: &str, b: &str) -> String {
    if a.trim().is_empty() {
        b.to_owned()
    } else {
        format!("{}\n{b}", a.trim_end_matches('\n'))
    }
}
