//! Quote an inquiry: price it with lilith-pricing, freeze the result as a new revision
//! (insert-only; triggers refuse UPDATE and DELETE) and move the inquiry to quoted.

use lilith_pricing::{quote, Policy, PriceBook, QuoteRequest};
use lilith_store::Ulid;

use crate::error::{IntakeError, Result};
use crate::intake::Intake;
use crate::machine::Action;
use crate::model::QuoteRev;
use crate::tx;

/// Longest a quote may stay valid (90 days).
pub const MAX_VALID_MS: i64 = 90 * 86_400_000;

fn decode(snapshot: &str) -> Result<lilith_pricing::Quote> {
    serde_json::from_str(snapshot).map_err(|e| IntakeError::Invalid(format!("snapshot: {e}")))
}

impl Intake {
    /// Price `req` against `book`/`policy` and freeze it, valid for `valid_ms`. Priced
    /// before the transaction, so a pricing refusal writes nothing.
    pub fn quote(
        &self,
        id: Ulid,
        book: &PriceBook,
        policy: &Policy,
        req: &QuoteRequest,
        valid_ms: i64,
    ) -> Result<QuoteRev> {
        if !(1..=MAX_VALID_MS).contains(&valid_ms) {
            return Err(IntakeError::Invalid(format!(
                "valid_ms must be 1..={MAX_VALID_MS}"
            )));
        }
        let q = quote(book, req, policy)?;
        let snapshot =
            serde_json::to_string(&q).map_err(|e| IntakeError::Invalid(e.to_string()))?;
        let now = self.now();
        let expires_ms = now.saturating_add(valid_ms);
        let qid = Ulid::new();
        let rev = self.store.write(|t| {
            let step = match tx::plan(t, id, Action::Quote) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            let (rev,) = t.one::<(i64,)>(
                "SELECT COALESCE(MAX(rev), 0) + 1 FROM intake_quotes WHERE inquiry_id = ?1",
                [id],
            )?;
            t.execute(
                "INSERT INTO intake_quotes
                 (id, inquiry_id, rev, snapshot, total_cents, created_ms, expires_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (qid, id, rev, &snapshot, q.total_cents, now, expires_ms),
            )?;
            tx::apply(t, id, Action::Quote, step, now)?;
            Ok(Ok(rev))
        })??;
        Ok(QuoteRev {
            id: qid,
            rev,
            total_cents: q.total_cents,
            quote: q,
            expires_ms,
        })
    }

    /// The newest quote revision, if any.
    pub fn latest_quote(&self, id: Ulid) -> Result<Option<QuoteRev>> {
        let Some((qid, rev, snap, expires_ms)) = self.store.read(|t| tx::latest_quote(t, id))?
        else {
            return Ok(None);
        };
        let q = decode(&snap)?;
        Ok(Some(QuoteRev {
            id: qid,
            rev,
            total_cents: q.total_cents,
            quote: q,
            expires_ms,
        }))
    }
}
