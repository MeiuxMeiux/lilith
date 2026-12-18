//! The outbox worker: the ONLY caller of [`Adapter::transmit`] (scripts/cerberus.sh).
//! Each due row is claimed (`sending`), rendered for its adapter's caps, and delivered
//! part by part with idem key `<row id>:<part>`; progress is written after every part.
//! Rate limits and transient errors retry with backoff; switched off, window closed or
//! capped hold the row (never dropped); blocked or forbidden fail it.

use lilith_store::params;

use crate::contract::{Health, Peer, SendError};
use crate::due::{Due, CLAIM, DUE};
use crate::outbox::Outbox;
use crate::registry::{Registry, Stepped};
use crate::render::render;
use crate::Result;

/// Delivers due outbox rows through the registered adapters.
#[allow(missing_debug_implementations)] // holds adapters
pub struct Worker {
    pub outbox: Outbox,
    pub adapters: Registry,
    /// First retry delay; doubles per attempt, capped at one hour.
    pub retry_ms: i64,
    /// Attempts before a retryable error fails the row.
    pub max_attempts: i64,
}

enum End {
    Sent,
    Retry(String),
    Hold(String),
    Fail(String),
}

impl Worker {
    pub fn new(outbox: Outbox, adapters: Registry) -> Self {
        Self {
            outbox,
            adapters,
            retry_ms: 30_000,
            max_attempts: 8,
        }
    }

    /// Deliver up to `limit` due rows.
    pub fn step(&self, limit: u32) -> Result<Stepped> {
        let now = (self.outbox.now)();
        let due = self
            .outbox
            .store
            .read(|c| c.all::<Due>(DUE, params![now, limit]))?;
        let mut out = Stepped::default();
        for d in due {
            let claimed = self
                .outbox
                .store
                .write(|c| c.execute(CLAIM, params![d.id, now]))?;
            if claimed == 0 {
                continue; // another worker took it
            }
            let end = self.one(&d);
            self.finish(d.id, d.attempts, end, &mut out)?;
        }
        Ok(out)
    }

    fn one(&self, d: &Due) -> End {
        let (id, channel) = (d.id, &d.channel);
        let Some(a) = self.adapters.get(channel) else {
            return End::Hold(format!("no adapter for channel {channel:?}"));
        };
        if a.health() == Health::Off {
            return End::Hold(SendError::Off.to_string());
        }
        let (to, reply) = match self.outbox.open_row(&d.to, &d.body) {
            Ok(v) => v,
            Err(e) => return End::Fail(e.to_string()),
        };
        let caps = a.caps();
        if d.group && !caps.groups {
            return End::Fail("platform cannot post in groups".into());
        }
        let (msgs, _) = render(
            &reply,
            caps,
            &Peer {
                id: to,
                group: d.group,
            },
        );
        for (i, mut m) in msgs.into_iter().enumerate().skip(d.parts.max(0) as usize) {
            m.idem_key = format!("{id}:{i}");
            match a.transmit(&m) {
                Ok(r) => {
                    let q = "UPDATE channels_outbox SET parts_sent = ?2, external_id = ?3 WHERE id = ?1";
                    let p = params![id, i as i64 + 1, r.external_id];
                    if let Err(e) = self.outbox.store.write(|c| c.execute(q, p)) {
                        return End::Retry(e.to_string());
                    }
                }
                Err(e @ (SendError::RateLimited | SendError::Transient(_))) => {
                    return End::Retry(e.to_string())
                }
                Err(e @ (SendError::Off | SendError::WindowClosed | SendError::Capped)) => {
                    return End::Hold(e.to_string())
                }
                Err(e @ (SendError::Blocked | SendError::NotAllowed)) => {
                    return End::Fail(e.to_string())
                }
            }
        }
        End::Sent
    }

    fn finish(&self, id: i64, attempts: i64, end: End, out: &mut Stepped) -> Result<()> {
        let now = (self.outbox.now)();
        let tries = attempts + 1;
        let (status, due, err) = match end {
            End::Sent => {
                out.sent += 1;
                ("sent", now, String::new())
            }
            End::Retry(e) if tries < self.max_attempts => {
                out.retried += 1;
                let wait = self.retry_ms.saturating_mul(1 << (tries - 1).min(20));
                ("queued", now + wait.min(3_600_000), e)
            }
            End::Retry(e) | End::Fail(e) => {
                out.failed += 1;
                ("failed", now, e)
            }
            End::Hold(e) => {
                out.held += 1;
                ("held", now, e)
            }
        };
        let q = "UPDATE channels_outbox SET status = ?2, due_ms = ?3, last_error = ?4,
            attempts = ?5, updated_ms = ?6 WHERE id = ?1";
        self.outbox
            .store
            .write(|c| c.execute(q, params![id, status, due, err, tries, now]))?;
        Ok(())
    }
}
