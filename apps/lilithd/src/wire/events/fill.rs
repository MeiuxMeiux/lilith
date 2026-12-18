//! DS-10 event blocks on the site: a page's `next_event` / `events_list` blocks lower
//! item-less; here they get their cards from the events plugin's public view (drafts,
//! private kinds and private notes never reach it), split upcoming/past in each event's
//! own zone at request time. Pages with such a block carry the [`TAG`]; when the shown
//! cards change (an edit, or an event passing), that tag is published so cached pages
//! re-render. Plugin off = every list empty ("No dates announced yet").

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

use lilith_kernel::plugins::Plugins;
use lilith_plugin_content::blocks::SkinBlock;
use lilith_plugin_events::jsonld::music_event;
use lilith_plugin_events::public::{split, Public};
use lilith_skin::render::{EventCard, EventList, EventMode, Page, MAX_EVENTS};
use lilith_store::Store;

/// Cache tag of every page that shows an event list (also the plugin id).
pub const TAG: &str = "events";

/// Digest of the cards last served; a different one publishes [`TAG`].
static LAST: AtomicU64 = AtomicU64::new(0);

/// Fill `page`'s event lists; `true` when the cards changed since the last fill (the
/// caller publishes [`TAG`] before rendering). A page with no event list is untouched.
pub fn fill_page(store: &Store, plugins: &Plugins, page: &mut Page, performer: &str) -> bool {
    let mut lists = Vec::new();
    collect(&mut page.blocks, &mut lists);
    if lists.is_empty() {
        return false;
    }
    let svc = super::service(store);
    let all = match plugins.is_enabled(TAG).unwrap_or(false) {
        true => svc.public().unwrap_or_default(),
        false => Vec::new(),
    };
    let (up, past) = split(all, svc.now());
    let mut h = DefaultHasher::new();
    for l in lists {
        let from = if l.mode == EventMode::Past {
            &past
        } else {
            &up
        };
        let want = l.event_kind.as_deref();
        l.items = from
            .iter()
            .filter(|p| want.is_none_or(|k| p.kind.as_str() == k))
            .take(MAX_EVENTS)
            .map(|p| card(p, performer))
            .collect();
        serde_json::to_string(&l.items)
            .unwrap_or_default()
            .hash(&mut h);
    }
    page.tags.push(TAG.into());
    let digest = h.finish();
    LAST.swap(digest, Ordering::Relaxed) != digest
}

/// Every event list in `blocks`, columns included.
fn collect<'a>(blocks: &'a mut [SkinBlock], out: &mut Vec<&'a mut EventList>) {
    for b in blocks.iter_mut() {
        match b {
            SkinBlock::Columns { columns } => columns.iter_mut().for_each(|c| collect(c, out)),
            SkinBlock::Events(l) => out.push(l),
            _ => {}
        }
    }
}

/// One public event as a card: venue and city as the place, its own ICS, its JSON-LD.
pub fn card(p: &Public, performer: &str) -> EventCard {
    let venue = p.venue.as_ref().map(|v| v.name.as_str()).unwrap_or("");
    let city = match p.venue.as_ref().map(|v| v.city.as_str()) {
        Some(c) if !c.is_empty() => c,
        _ => p.city.as_str(),
    };
    let place = [venue, city]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let ld = music_event(p, performer);
    EventCard {
        title: p.title.clone(),
        date: p.date.clone(),
        time: p.time.clone(),
        at: ld["startDate"].as_str().unwrap_or_default().to_string(),
        place,
        ticket_url: Some(p.ticket_url.clone()).filter(|u| !u.is_empty()),
        ics: format!("/p/events/{}.ics", p.id),
        cancelled: p.cancelled,
        jsonld: Some(ld.to_string()),
    }
}
