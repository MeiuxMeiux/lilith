//! The mail half of the receipts relay: commerce-owned templates compiled through the
//! mail plugin's `Mailer` against the default skin, queued through mail's scoped ctx.

use lilith_plugin_commerce::ReceiptKind as Kind;
use lilith_plugin_mail::lists::VaultSealer;
use lilith_plugin_mail::send::outbox::insert;
use lilith_plugin_mail::send::{Message, Status, Stream};
use lilith_plugin_mail::templates::{queue, Envelope, Mailer, Queued, Theme};

use super::tpl::{templates, PAID, REFUND};
use super::Relayed;
use crate::wire::mail::ID as MAIL;
use crate::wire::Wiring;

/// Mail side: wiring (late-bound host), compiled templates (None = held), sender.
pub struct Mail {
    wiring: Wiring,
    mailer: Option<Mailer>,
    from: String,
}

impl Mail {
    pub fn new(w: &Wiring, product: &str, from: &str) -> Self {
        let built = crate::skin::fonts()
            .and_then(|f| crate::skin::pack(&f))
            .and_then(|p| Mailer::new(&p, product, &templates()).map_err(|e| e.to_string()));
        let mailer = built
            .inspect_err(|e| tracing::warn!(error = %e, "commerce receipt templates off"))
            .ok();
        Self {
            wiring: w.clone(),
            mailer,
            from: from.into(),
        }
    }

    /// Queue (or hold) each receipt not already in mail's outbox. Mail not attached or
    /// disabled = Err (nothing written; the caller logs and retries on the next write).
    pub fn send(&self, rs: &super::Batch, now: i64, o: &mut Relayed) -> Result<(), String> {
        let (plugins, host) = self.wiring.get()?;
        let scoped = plugins
            .scoped(MAIL, host)
            .map_err(|e| format!("mail off: {e}"))?;
        let ctx = scoped.ctx();
        let sealer = VaultSealer::from_ctx(&ctx).map_err(|e| e.to_string())?;
        let e = |e: lilith_sdk::caps::CapError| e.to_string();
        for (r, to) in rs {
            let key = r.idem_key();
            let seen: Vec<(i64,)> = ctx
                .all("SELECT id FROM mail_outbox WHERE idem_key = ?1", &[&key])
                .map_err(e)?;
            if !seen.is_empty() {
                o.skipped += 1;
                continue;
            }
            let id = match r.kind {
                Kind::Paid => PAID,
                Kind::Refund => REFUND,
            };
            let env = Envelope {
                idem_key: key,
                stream: Stream::Transactional,
                to: to.clone().unwrap_or_default(),
                from: self.from.clone(),
                theme: Theme::Light,
            };
            let held = match (to, &self.mailer) {
                (Some(_), Some(m)) => {
                    let q = queue(&ctx, &sealer, m, id, &r.vars(), &env, now).map_err(e)?;
                    matches!(q, Queued::Held { .. })
                }
                (None, _) => hold(&ctx, &sealer, &env, id, "no email on order", now).map_err(e)?,
                (_, None) => {
                    hold(&ctx, &sealer, &env, id, "receipt templates off", now).map_err(e)?
                }
            };
            if held {
                tracing::warn!(order = %r.order, kind = r.kind.as_str(), "receipt held");
                o.held += 1;
            } else {
                o.queued += 1;
            }
        }
        Ok(())
    }
}

/// Insert a held row with `why` (never sent; a human sees it).
fn hold<H>(
    ctx: &lilith_sdk::caps::Ctx<'_, H>,
    sealer: &VaultSealer,
    env: &Envelope,
    template: &str,
    why: &str,
    now: i64,
) -> Result<bool, lilith_sdk::caps::CapError> {
    let m = Message {
        idem_key: env.idem_key.clone(),
        stream: env.stream,
        to: env.to.clone(),
        from: env.from.clone(),
        subject: format!("(held) template {template}"),
        text: String::new(),
        html: None,
        headers: Vec::new(),
        unsub: None,
    };
    insert(ctx, sealer, &m, (Status::Held, Some(why)), now).map(|_| true)
}
