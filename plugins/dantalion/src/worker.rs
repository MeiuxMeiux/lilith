//! The backfill worker: one page per [`Worker::step`]. Order of a step: pick the due
//! cursor, wait out the source's polite gap (the last-asked stamp is in the store, so
//! a restart does not hammer), stamp, fetch, then land the items and the cursor in one
//! transaction. A source error backs that cursor off; other watches carry on.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::cursor::{self, Due};
pub use crate::pace::{Pace, Step};
use crate::source::Source;
use crate::{archive, Archive, Error, Result};

/// Sleep for the given milliseconds (tests advance a hand clock instead).
pub type Sleep = Arc<dyn Fn(i64) + Send + Sync>;

/// The worker over the archive and the host's registered sources.
#[derive(Clone)]
pub struct Worker {
    archive: Archive,
    sources: BTreeMap<String, Arc<dyn Source>>,
    pace: Pace,
    sleep: Sleep,
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<&String> = self.sources.keys().collect();
        f.debug_struct("Worker")
            .field("sources", &ids)
            .field("pace", &self.pace)
            .finish()
    }
}

fn failed(d: &Due, error: String) -> Step {
    let (community, kind) = (d.community.clone(), d.kind.as_str());
    Step::Failed {
        community,
        kind,
        error,
    }
}

impl Worker {
    pub fn new(archive: Archive, pace: Pace, sleep: Sleep) -> Self {
        let sources = BTreeMap::new();
        Self {
            archive,
            sources,
            pace,
            sleep,
        }
    }

    /// Register a source under its id (a later one with the same id replaces it).
    pub fn with_source(mut self, s: Arc<dyn Source>) -> Self {
        self.sources.insert(s.id().to_string(), s);
        self
    }

    /// Fetch and land one page, or say nothing is due.
    pub fn step(&self) -> Result<Step> {
        let (store, now) = (&self.archive.store, self.archive.now());
        let Some(due) = store.read(|c| cursor::next(c, now, self.pace.refresh_ms))? else {
            return Ok(Step::Idle);
        };
        let Some(src) = self.sources.get(&due.source) else {
            let e = Error::UnknownSource(due.source.clone()).to_string();
            store.write(|c| cursor::fail(c, &due, &e, now, self.pace.backoff_ms))?;
            return Ok(failed(&due, e));
        };
        let last = store.read(|c| cursor::last_asked(c, &due.source))?;
        if let Some(wait) = last.map(|l| l + self.pace.gap_ms - now).filter(|w| *w > 0) {
            (self.sleep)(wait);
        }
        let at = self.archive.now();
        store.write(|c| cursor::stamp(c, &due.source, at))?;
        let limit = self.pace.limit;
        match src.page(&due.req(limit)) {
            Ok(items) => {
                let done = store.write(|c| {
                    archive::put(c, &due.source, at, &items)?;
                    cursor::land(c, &due, &items, limit, at)
                })?;
                let (community, kind) = (due.community.clone(), due.kind.as_str());
                let items = items.len();
                Ok(Step::Fetched {
                    community,
                    kind,
                    items,
                    done,
                })
            }
            Err(msg) => {
                let e = Error::Source {
                    id: due.source.clone(),
                    msg,
                }
                .to_string();
                store.write(|c| cursor::fail(c, &due, &e, at, self.pace.backoff_ms))?;
                Ok(failed(&due, e))
            }
        }
    }

    /// Step until nothing is due or `max` steps ran; every step's result in order.
    pub fn run(&self, max: usize) -> Result<Vec<Step>> {
        let mut out = Vec::new();
        while out.len() < max {
            match self.step()? {
                Step::Idle => break,
                s => out.push(s),
            }
        }
        Ok(out)
    }
}
