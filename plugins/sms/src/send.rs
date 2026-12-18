//! The send path. Checks in order, each refusal recorded on the row: state `ok` (a
//! non-live state has no provider handle at all), opt-out, quiet hours, day cap, then
//! the ledger reserve. Only then is the pinned provider called.

use crate::error::{sql_int, Refusal, Result, SmsError};
use crate::live::Mode;
use crate::outbox::{self, Outgoing, Sent};
use crate::{optout, seal, Sms, State, SCOPE};

impl Sms {
    /// Queue `m` (idempotent on its key) and try to send it now.
    pub fn send(&self, m: &Outgoing) -> Result<Sent> {
        m.validate()?;
        let now_ms = self.now();
        let now = sql_int(now_ms)?;
        let sealer = self.sealer.as_ref();
        let (id, status, pid) = seal::write(&self.store, |t| outbox::upsert(t, sealer, m, now))?;
        if status == "sent" {
            let provider_id = pid.unwrap_or_default();
            return Ok(Sent {
                id,
                provider_id,
                duplicate: true,
            });
        }
        let refuse = |r: Refusal| -> Result<Sent> {
            let code = r.code();
            self.store
                .write(|t| outbox::mark(t, id, "refused", Some(&code), now))?;
            Err(SmsError::Refused(r))
        };
        let live = match self.mode()? {
            Mode::Live(l) if l.state() == State::Ok => l,
            Mode::Live(l) => return refuse(Refusal::NotOk(l.state())),
            Mode::Inert(s) => return refuse(Refusal::NotOk(s)),
        };
        let day = self.cfg.local_day(now_ms);
        let quiet = self.cfg.quiet(now_ms);
        let cap = i64::from(self.cfg.day_cap);
        let gate = seal::write(&self.store, |t| {
            if optout::opted_out(t, sealer, &m.to, now)? {
                return Ok(Err(Refusal::OptedOut));
            }
            if quiet {
                return Ok(Err(Refusal::QuietHours));
            }
            if outbox::used(t, day)? >= cap {
                return Ok(Err(Refusal::DayCap));
            }
            Ok(Ok(outbox::claim(t, id, day, now)?))
        })?;
        match gate {
            Err(r) => return refuse(r),
            Ok(false) => return Err(SmsError::InFlight(id)),
            Ok(true) => {}
        }
        let price = self.cfg.price_micros;
        let hold = match self.budget.reserve(SCOPE, price) {
            Ok(h) => h,
            Err(why) => return refuse(Refusal::Budget(why)),
        };
        let sent = live.provider().send(&m.purpose, &m.to, &m.body);
        let done = sql_int(self.now())?;
        match sent {
            Ok(provider_id) => {
                self.budget.commit(&hold, price);
                let p = Some(provider_id.as_str());
                self.store.write(|t| outbox::mark(t, id, "sent", p, done))?;
                Ok(Sent {
                    id,
                    provider_id,
                    duplicate: false,
                })
            }
            Err(e) => {
                self.budget.release(&hold);
                let why = e.to_string();
                self.store
                    .write(|t| outbox::mark(t, id, "failed", Some(&why), done))?;
                Err(e)
            }
        }
    }
}
