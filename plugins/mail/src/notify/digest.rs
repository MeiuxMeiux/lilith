//! The daily digest (`mail.notify.digest`): the host gathers tomorrow's counts and
//! lists; this renders plain text and sends it to staff who want it. A digest with
//! nothing to say is never sent (each recipient gets a skipped log row instead).

use lilith_sdk::caps::{CapError, Ctx};

use super::deliver::{key, notify_all, Notice, Recipient, Tally};
use super::{log, Kind};
use crate::lists::Sealer;

/// One day's digest. `day` is the local date it covers (`YYYY-MM-DD`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Digest {
    pub day: String,
    /// Labelled counts, e.g. ("seats booked", 12). Zero counts are left out of the text.
    pub counts: Vec<(String, i64)>,
    /// Sections of named items, e.g. ("certificates expiring", ["Ana: first aid"]).
    pub lists: Vec<(String, Vec<String>)>,
}

impl Digest {
    /// True when every count is zero and every list is empty.
    pub fn is_empty(&self) -> bool {
        self.counts.iter().all(|c| c.1 == 0) && self.lists.iter().all(|l| l.1.is_empty())
    }

    /// The plain-text body (counts first, then each non-empty section).
    pub fn text(&self) -> String {
        let mut out = format!("Digest for {}\n", self.day);
        for (label, n) in self.counts.iter().filter(|c| c.1 != 0) {
            out.push_str(&format!("\n{label}: {n}"));
        }
        for (title, items) in self.lists.iter().filter(|l| !l.1.is_empty()) {
            out.push_str(&format!("\n\n{title}"));
            for i in items {
                out.push_str(&format!("\n- {i}"));
            }
        }
        out.push('\n');
        out
    }
}

/// Send `d` to every recipient who wants the digest, once per (day, user).
pub fn send<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    (from, product): (&str, &str),
    d: &Digest,
    to: &[Recipient],
    now_ms: i64,
) -> Result<Tally, CapError> {
    if d.is_empty() {
        let mut t = Tally::default();
        for r in to {
            let k = key(Kind::DigestDaily, &d.day, &r.user);
            let fresh = log::record(
                ctx,
                &k,
                (Kind::DigestDaily, &r.user),
                None,
                Some(log::EMPTY),
                now_ms,
            )?;
            if !fresh {
                t.repeat += 1;
            }
        }
        return Ok(t);
    }
    let n = Notice {
        kind: Kind::DigestDaily,
        reference: d.day.clone(),
        subject: format!("{product}: digest for {}", d.day),
        text: d.text(),
        html: None,
    };
    notify_all(ctx, s, from, &n, to, now_ms)
}
