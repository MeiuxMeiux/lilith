//! Links items around their caps (count 64, label/title 80, note 140 chars).
use super::strs::{chars, label, url};
use super::Rng;
use lilith_skin::render::LinkItem;
use lilith_skin::render::{LINKS_MAX_ITEMS, LINKS_MAX_LABEL, LINKS_MAX_NOTE};

fn sized(r: &mut Rng, cap: usize) -> String {
    match r.below(6) {
        0 => chars(r, cap),
        1 => chars(r, cap + 1),
        _ => label(r),
    }
}

pub fn link_item(r: &mut Rng) -> LinkItem {
    let label = if r.one_in(10) {
        " \t".into()
    } else {
        sized(r, LINKS_MAX_LABEL)
    };
    let note = r.one_in(2).then(|| sized(r, LINKS_MAX_NOTE));
    LinkItem {
        label,
        href: url(r),
        note,
    }
}

pub fn link_items(r: &mut Rng) -> Vec<LinkItem> {
    let n = match r.below(8) {
        0 => LINKS_MAX_ITEMS,
        1 => LINKS_MAX_ITEMS + 1 + r.below(4),
        _ => r.below(6),
    };
    (0..n).map(|_| link_item(r)).collect()
}

pub fn links_title(r: &mut Rng) -> Option<String> {
    r.one_in(3).then(|| sized(r, LINKS_MAX_LABEL))
}
