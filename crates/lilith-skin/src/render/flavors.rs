//! Flavor gallery (DS-24): a demo of the site's skins. "Our picks" first (name buttons),
//! then the strip of every flavor with a live same-origin thumbnail (`/?skin=<id>` in a
//! lazy, inert iframe), its name, one-line idea and change note, and a real `<button>`
//! that tries it. The `flavors` island adds the dock (previous / next, light or dark,
//! shortlist, "this one", rating, comment) and the phone-width compare. No generate button.
use serde::{Deserialize, Serialize};

use super::url::esc;

/// Most flavors in one gallery; longest name, idea and note.
pub const MAX_FLAVORS: usize = 24;
const MAX_NAME: usize = 60;
const MAX_LINE: usize = 200;

/// One flavor: a skin pack id plus its display copy; `pick` puts it in "Our picks".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flavor {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub idea: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub pick: bool,
}

/// The gallery block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlavorGallery {
    #[serde(default)]
    pub title: Option<String>,
    pub items: Vec<Flavor>,
}

/// A skin id: `[a-z0-9-]{1,48}`, no leading dash.
pub fn skin_id_ok(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn line_ok(s: &Option<String>) -> bool {
    s.as_deref().is_none_or(|t| t.chars().count() <= MAX_LINE)
}

impl Flavor {
    fn ok(&self) -> bool {
        skin_id_ok(&self.id)
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= MAX_NAME
            && line_ok(&self.idea)
            && line_ok(&self.note)
    }

    fn pick_html(&self) -> String {
        let (id, name) = (&self.id, esc(&self.name));
        format!("<li><button type=\"button\" class=\"li-flavor-try\" data-skin=\"{id}\">{name}</button></li>")
    }

    fn card_html(&self) -> String {
        let (id, name) = (&self.id, esc(&self.name));
        let p = |class: &str, t: &Option<String>| {
            t.as_deref()
                .filter(|t| !t.trim().is_empty())
                .map_or_else(String::new, |t| {
                    format!("<p class=\"{class}\">{}</p>", esc(t))
                })
        };
        format!(
            "<li class=\"li-flavor\" data-skin=\"{id}\"><div class=\"li-flavor-thumb\">\
             <iframe src=\"/?skin={id}\" loading=\"lazy\" title=\"{name} preview\" \
             tabindex=\"-1\" aria-hidden=\"true\" inert></iframe></div>\
             <h3 class=\"li-flavor-name\">{name}</h3>{}{}\
             <button type=\"button\" class=\"li-flavor-try\" data-skin=\"{id}\">Try {name}</button></li>",
            p("li-flavor-idea", &self.idea),
            p("li-flavor-note", &self.note),
        )
    }
}

impl FlavorGallery {
    /// Within caps: 1..=MAX_FLAVORS valid flavors, ids unique, a short title.
    pub fn ok(&self) -> bool {
        let mut ids: Vec<&str> = self.items.iter().map(|f| f.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        (1..=MAX_FLAVORS).contains(&self.items.len())
            && ids.len() == self.items.len()
            && self.items.iter().all(Flavor::ok)
            && self
                .title
                .as_deref()
                .is_none_or(|t| t.chars().count() <= MAX_LINE)
    }

    /// The gallery markup; an over-cap gallery renders nothing but its title.
    pub fn html(&self) -> String {
        let h = self.title.as_deref().filter(|t| !t.trim().is_empty());
        let h = h.map_or_else(String::new, |t| format!("<h2>{}</h2>", esc(t)));
        if !self.ok() {
            return h;
        }
        let picks: String = self
            .items
            .iter()
            .filter(|f| f.pick)
            .map(Flavor::pick_html)
            .collect();
        let picks = if picks.is_empty() {
            picks
        } else {
            format!("<h3 class=\"li-flavor-picks-h\">Our picks</h3><ul class=\"li-flavor-picks\">{picks}</ul>")
        };
        let cards: String = self.items.iter().map(Flavor::card_html).collect();
        format!(
            "<section class=\"li-flavors\" data-island=\"flavors\">{h}{picks}\
             <ul class=\"li-flavor-strip\">{cards}</ul></section>"
        )
    }
}
