//! Mail plugin wiring (W1-06a): the `mail.send` job drains the outbox through the
//! plugin's SCOPED context (`Plugins::scoped`: secret refs are swapped inside the vault
//! boundary) with the vault-backed sealer (notes/mail.md, notes/sdk.md).
//! Job handlers are sync and drain is async: [`block_on`] reuses the current tokio
//! runtime from a blocking thread (the ticker runs ticks in `spawn_blocking`), or builds
//! a one-off current-thread runtime when there is none. Never call it from async code.
//! The webhook routes ([`hook`]), public list routes ([`list`]) and the admin API
//! ([`HostGate`], W1-06c) are all wired here; routes exist but an unwired runner is 404.

use std::future::Future;
use std::sync::Arc;

use lilith_auth::session::Sessions;
use lilith_kernel::config::Loaded;
use lilith_ledger::StoreLedger;
use lilith_plugin_mail::admin::{self, Admin};
use lilith_plugin_mail::lists::{self, Lists, VaultSealer};
use lilith_plugin_mail::send::{self, Drained, Limits};
use lilith_plugin_mail::{hooks, Mail};
use lilith_sdk::Plugin;
use lilith_store::Store;

use super::mail_gate::HostGate;
use super::Wiring;

/// Plugin id (also its table prefix and permission namespace).
pub const ID: &str = "mail";

/// The mail plugin; its runners read `wiring` once boot attaches it (each call builds a
/// fresh scoped ctx + sealer, so the late-bound host is read at request time, not here).
/// The admin [`HostGate`] resolves sessions/RBAC/ledger per call.
pub fn plugin(
    wiring: &Wiring,
    store: &Store,
    loaded: &Loaded,
    listen: &str,
    sessions: &Sessions,
    ledger: &Arc<StoreLedger>,
) -> Arc<dyn Plugin> {
    let (ws, wh, wl, wa) = (
        wiring.clone(),
        wiring.clone(),
        wiring.clone(),
        wiring.clone(),
    );
    let gate = HostGate::new(sessions.clone(), store.clone(), ledger.clone());
    let (from, domain, base) = super::mail_admin::cfg(loaded, listen);
    let (lfrom, lbase) = (from.clone(), base.clone());
    let mailer = super::mail_admin::mailer(&loaded.config.name).map(Arc::new);
    let mail = Mail::with_runner(move |_payload| {
        drain(&ws, super::now_ms()).map(|d| {
            tracing::info!(
                sent = d.sent,
                failed = d.failed,
                held = d.held,
                retried = d.retried,
                "mail.send drained"
            );
        })
    })
    .with_hooks(move |call| hook(&wh, call, super::now_ms()))
    .with_lists(move |call| list_from(&wl, call, (&lfrom, &lbase), super::now_ms()))
    .with_product(&loaded.config.name)
    .with_admin(move |call| {
        let Ok((plugins, host)) = wa.get() else {
            return admin::Reply::failed();
        };
        let Ok(scoped) = plugins.scoped(ID, host) else {
            return admin::Reply::failed();
        };
        let ctx = scoped.ctx();
        let Ok(sealer) = VaultSealer::from_ctx(&ctx) else {
            return admin::Reply::failed();
        };
        let a = Admin::new(&sealer, &from, &domain, &base);
        let a = match &mailer {
            Some(m) => a.with_mailer(m),
            None => a,
        };
        admin::handle(&a, &ctx, &gate, &call, super::now_ms())
    });
    Arc::new(mail)
}

/// One drain of the outbox at `now_ms`. Disabled plugin = error (no context).
pub fn drain(w: &Wiring, now_ms: i64) -> Result<Drained, String> {
    let (plugins, host) = w.get()?;
    let scoped = plugins.scoped(ID, host).map_err(|e| e.to_string())?;
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).map_err(|e| e.to_string())?;
    block_on(send::drain(&ctx, &sealer, Limits::default(), now_ms))?.map_err(|e| e.to_string())
}

/// Verify and apply one webhook call through the plugin's scoped context. Not attached or
/// disabled = [`hooks::Reply::Failed`] (transient; the provider retries).
pub fn hook(w: &Wiring, call: hooks::Call, now_ms: i64) -> hooks::Reply {
    let Ok((plugins, host)) = w.get() else {
        return hooks::Reply::Failed;
    };
    let Ok(scoped) = plugins.scoped(ID, host) else {
        return hooks::Reply::Failed;
    };
    let ctx = scoped.ctx();
    let Ok(sealer) = VaultSealer::from_ctx(&ctx) else {
        return hooks::Reply::Failed;
    };
    hooks::handle(&ctx, &sealer, &call, now_ms)
}

/// Apply one public list call (confirm / one-click unsubscribe / export) through the
/// scoped context. Not attached or disabled = [`lists::Reply::Failed`].
pub fn list(w: &Wiring, call: lists::Call, now_ms: i64) -> lists::Reply {
    list_from(w, call, ("", ""), now_ms)
}

/// [`list`] with the confirm mail's sender and mount URL (form subscribe, W3-06b).
pub fn list_from(w: &Wiring, call: lists::Call, mail: (&str, &str), now_ms: i64) -> lists::Reply {
    let Ok((plugins, host)) = w.get() else {
        return lists::Reply::Failed;
    };
    let Ok(scoped) = plugins.scoped(ID, host) else {
        return lists::Reply::Failed;
    };
    let ctx = scoped.ctx();
    let Ok(sealer) = VaultSealer::from_ctx(&ctx) else {
        return lists::Reply::Failed;
    };
    let l = Lists::new(&sealer).with_mail(mail.0, mail.1);
    lists::handle(&l, &ctx, &call, now_ms)
}

/// Run `f` to completion from sync code (see the module docs).
pub fn block_on<F: Future>(f: F) -> Result<F::Output, String> {
    match tokio::runtime::Handle::try_current() {
        Ok(h) => Ok(h.block_on(f)),
        Err(_) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map(|rt| rt.block_on(f))
            .map_err(|e| format!("mail runtime: {e}")),
    }
}
