//! The `flavor_gallery` block (DS-24): the skins demo. Stored as
//! `{"kind":"flavor_gallery","title"?,"picks"?:[id],"flavors":[{id,name,idea?,note?}]}`;
//! `picks` (ids, in order) fill the "Our picks" row. Thumbnails are live same-origin
//! frames of `/?skin=<id>` (lilithd answers that preview, frameable by this origin only);
//! the `flavors` island adds the dock, compare and feedback (lilithd `/skin/feedback`).
//! Over any skin cap, or a pick naming no flavor = placeholder.

use serde::{Deserialize, Serialize};

use lilith_skin::render::{Flavor as SkinFlavor, FlavorGallery as SkinGallery};

use super::{md_esc, SkinBlock as S, PLACEHOLDER};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlavorGallery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<String>,
    pub flavors: Vec<FlavorItem>,
}

/// One stored flavor; absent optional fields stay absent on re-serialize.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlavorItem {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idea: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl FlavorGallery {
    fn picks_ok(&self) -> bool {
        self.picks.len() <= self.flavors.len()
            && self
                .picks
                .iter()
                .all(|p| self.flavors.iter().any(|f| &f.id == p))
    }

    /// Picks first (in pick order), then the rest in stored order.
    fn skin(self) -> SkinGallery {
        let rank = |id: &str| self.picks.iter().position(|p| p == id);
        let mut items: Vec<(Option<usize>, SkinFlavor)> = self
            .flavors
            .iter()
            .map(|f| {
                let r = rank(&f.id);
                let flavor = SkinFlavor {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    idea: f.idea.clone(),
                    note: f.note.clone(),
                    pick: r.is_some(),
                };
                (r, flavor)
            })
            .collect();
        items.sort_by_key(|(r, _)| r.unwrap_or(usize::MAX));
        SkinGallery {
            title: self.title,
            items: items.into_iter().map(|(_, f)| f).collect(),
        }
    }

    fn valid(&self) -> Option<SkinGallery> {
        let s = self.clone().skin();
        (self.picks_ok() && s.ok()).then_some(s)
    }

    /// Searchable words: title, flavor names, ideas and notes.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        let items = self.flavors.iter().flat_map(|f| {
            std::iter::once(f.name.as_str())
                .chain(f.idea.as_deref())
                .chain(f.note.as_deref())
        });
        self.title.as_deref().into_iter().chain(items)
    }

    /// Markdown: optional `## title`, then `- name — idea` per flavor.
    pub fn markdown(self) -> String {
        if self.valid().is_none() {
            return PLACEHOLDER.into();
        }
        let mut lines = Vec::new();
        if let Some(t) = self.title.as_deref().filter(|t| !t.trim().is_empty()) {
            lines.extend([format!("## {}", md_esc(t)), String::new()]);
        }
        for f in &self.flavors {
            let mut l = format!("- {}", md_esc(&f.name));
            if let Some(i) = f.idea.as_deref().filter(|i| !i.trim().is_empty()) {
                l.push_str(&format!(" — {}", md_esc(i)));
            }
            lines.push(l);
        }
        lines.join("\n")
    }
}

/// Lower to the skin; an invalid gallery becomes the placeholder.
pub(super) fn lower(b: FlavorGallery) -> S {
    match b.valid() {
        Some(s) => S::Flavors(s),
        None => S::Paragraph {
            text: PLACEHOLDER.into(),
        },
    }
}
