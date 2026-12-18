//! W4-05d IndexNow on publish. The content tree's publish observer ([`IndexQueue::observer`])
//! hands the ids that went live to one shared queue. Inert until the site attaches egress
//! and a configured base (`https://<domain>`), and silent while `site.indexnow` is off:
//! nothing is queued, so nothing is sent. Pings run off the request path in a spawned
//! task, one per [`WINDOW`] (or at once at [`BATCH`] URLs), through [`super::indexnow::ping`]
//! (egress capability `seo:indexnow`, free). A failed ping is logged and dropped, never
//! retried in a loop; the publish already succeeded.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use lilith_egress::Egress;
use lilith_plugin_content::discover::visible;
use lilith_plugin_content::tree::Observer;
use lilith_store::Store;
use serde_json::json;

use super::indexnow::{ping, Ping, MAX_URLS, ON};
use super::security::site_settings;
use super::HOME;

/// One ping per window of publishes.
pub const WINDOW: Duration = Duration::from_secs(5);
/// A batch this big pings at once.
pub const BATCH: usize = 100;

#[derive(Debug)]
struct Link {
    egress: Arc<Egress>,
    origin: String,
}

#[derive(Debug, Default)]
struct Pending {
    urls: Vec<String>,
    armed: bool,
}

/// The shared publish -> IndexNow queue.
#[derive(Debug)]
pub struct IndexQueue {
    store: Store,
    link: OnceLock<Link>,
    pending: Mutex<Pending>,
    pings: AtomicUsize,
}

/// Attach the booted egress when a domain is configured (a localhost base never pings).
pub(super) fn wire(b: &crate::Booted, base: &str) {
    if b.loaded.config.domain.is_some() {
        b.index.attach(b.egress.clone(), base);
    }
}

impl IndexQueue {
    /// An inert queue over `store` (nothing happens until [`IndexQueue::attach`]).
    pub fn new(store: Store) -> Arc<Self> {
        Arc::new(Self {
            store,
            link: OnceLock::new(),
            pending: Mutex::new(Pending::default()),
            pings: AtomicUsize::new(0),
        })
    }

    /// Attach egress and the site's base URL, once (a second call is ignored).
    pub fn attach(&self, egress: Arc<Egress>, origin: &str) -> bool {
        let origin = origin.trim_end_matches('/').to_string();
        self.link.set(Link { egress, origin }).is_ok()
    }

    /// The content tree observer feeding this queue.
    pub fn observer(self: &Arc<Self>) -> Observer {
        let q = self.clone();
        Arc::new(move |ids: &[String]| q.published(ids))
    }

    /// Pings that reached egress (sent or failed there).
    pub fn pings(&self) -> usize {
        self.pings.load(Ordering::SeqCst)
    }

    /// Queue the page URLs of `ids` (visible ones only), arming one flush per window.
    pub fn published(self: &Arc<Self>, ids: &[String]) {
        let Some(link) = self.link.get() else { return };
        let urls = match self.urls(&link.origin, ids) {
            Ok(u) if !u.is_empty() => u,
            Ok(_) => return,
            Err(e) => return tracing::warn!(error = %e, "indexnow: publish lookup failed"),
        };
        let mut p = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let room = MAX_URLS.saturating_sub(p.urls.len());
        p.urls.extend(urls.into_iter().take(room));
        let now = p.urls.len() >= BATCH;
        if p.armed && !now {
            return;
        }
        let Ok(rt) = tokio::runtime::Handle::try_current() else {
            return;
        };
        p.armed = true;
        let q = self.clone();
        rt.spawn(async move {
            if !now {
                tokio::time::sleep(WINDOW).await;
            }
            q.flush().await;
        });
    }

    /// Ping everything queued now, in one request. `None` when nothing was queued.
    pub async fn flush(&self) -> Option<Result<Ping, String>> {
        let link = self.link.get()?;
        let urls = {
            let mut p = self.pending.lock().ok()?;
            p.armed = false;
            std::mem::take(&mut p.urls)
        };
        if urls.is_empty() {
            return None;
        }
        let got = ping(&self.store, &link.egress, &link.origin, &urls).await;
        if !matches!(got, Ok(Ping::Off | Ping::Nothing)) {
            self.pings.fetch_add(1, Ordering::SeqCst);
        }
        if let Err(e) = &got {
            tracing::warn!(error = %e, urls = urls.len(), "indexnow: ping failed, dropped");
        }
        Some(got)
    }

    /// Absolute URLs of the visible nodes among `ids`; empty while IndexNow is off.
    fn urls(&self, origin: &str, ids: &[String]) -> lilith_store::Result<Vec<String>> {
        self.store.read(|c| {
            if site_settings(c)?.get(ON) != Some(&json!(true)) {
                return Ok(Vec::new());
            }
            let all = visible(c).map_err(|e| lilith_store::Error::Refused(e.to_string()))?;
            Ok(all
                .into_iter()
                .filter(|e| ids.contains(&e.id))
                .map(|e| match e.path.as_str() {
                    HOME => format!("{origin}/"),
                    p => format!("{origin}/{p}"),
                })
                .collect())
        })
    }
}
