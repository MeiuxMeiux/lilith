//! W5-04b receipts relay: commerce's payment event rows (written by its single payment
//! writer in the order's own tx) are the outbox; after each commerce write this relays
//! due events into the mail plugin's outbox through mail's scoped ctx, on the
//! transactional stream. Idempotent per order and kind (mail's unique idem key, checked
//! first), so a duplicate event never sends twice. Receipts go to the contact email
//! frozen on the order at checkout (W5-04c); none or a render refusal = row `held`. Mail disabled
//! or compiled out = no row, logged; the order is never affected.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_kernel::config::Loaded;
use lilith_plugin_commerce::{Commerce, Receipt};

/// Events looked at per relay pass.
const BATCH: u32 = 100;

/// Receipts with their recipient (None = no email on the order).
type Batch = [(Receipt, Option<String>)];

/// What one relay pass did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Relayed {
    pub queued: usize,
    pub held: usize,
    pub skipped: usize,
}

/// The relay: the shop, mail's wiring and a cursor.
#[allow(missing_debug_implementations)] // holds service handles
pub struct Receipts {
    shop: Commerce,
    cursor: AtomicI64,
    #[cfg(feature = "mail")]
    mail: mail::Mail,
}

impl Receipts {
    pub fn new(shop: Commerce, w: &crate::wire::Wiring, product: &str, from: &str) -> Self {
        #[cfg(not(feature = "mail"))]
        let _ = (w, product, from);
        Self {
            shop,
            cursor: AtomicI64::new(0),
            #[cfg(feature = "mail")]
            mail: mail::Mail::new(w, product, from),
        }
    }

    /// Relay every due receipt after the cursor. Errors are logged by the caller.
    pub fn relay(&self, now_ms: i64) -> Result<Relayed, String> {
        let mut out = Relayed::default();
        loop {
            let after = self.cursor.load(Ordering::SeqCst);
            let due = self
                .shop
                .receipts_due(after, BATCH)
                .map_err(|e| e.to_string())?;
            let Some(last) = due.last().map(|d| d.seq) else {
                return Ok(out);
            };
            let mut rs = Vec::with_capacity(due.len());
            for d in &due {
                let r = self
                    .shop
                    .receipt(d.order, d.kind)
                    .map_err(|e| e.to_string())?;
                let to = self.shop.order_email(r.order).map_err(|e| e.to_string())?;
                rs.push((r, to));
            }
            self.send(&rs, now_ms, &mut out)?;
            self.cursor.fetch_max(last, Ordering::SeqCst);
        }
    }

    #[cfg(feature = "mail")]
    fn send(&self, rs: &Batch, now: i64, o: &mut Relayed) -> Result<(), String> {
        self.mail.send(rs, now, o)
    }

    #[cfg(not(feature = "mail"))]
    fn send(&self, rs: &Batch, _: i64, o: &mut Relayed) -> Result<(), String> {
        tracing::info!(n = rs.len(), "mail compiled out; receipts not sent");
        o.skipped += rs.len();
        Ok(())
    }
}

/// The relay for `c`, sender `no-reply@<domain>` (the bare listen host without one).
pub fn build(c: &Commerce, w: &crate::wire::Wiring, l: &Loaded, at: &str) -> Arc<Receipts> {
    let d = l
        .config
        .domain
        .as_deref()
        .unwrap_or(at)
        .to_ascii_lowercase();
    let from = format!("no-reply@{}", d.split(':').next().unwrap_or("localhost"));
    let r = Receipts::new(c.clone(), w, &l.config.name, &from);
    Arc::new(r)
}

#[path = "commerce_receipt_layer.rs"]
mod layer;
#[cfg(feature = "mail")]
#[path = "commerce_receipt_mail.rs"]
mod mail;
#[cfg(feature = "mail")]
#[path = "commerce_receipt_tpl.rs"]
pub mod tpl;

pub use layer::wrap;
