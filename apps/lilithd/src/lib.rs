//! lilithd: the single server binary (card D0-01, milestone M0 "boot an empty server").
//!
//! [`boot::boot`] loads config, runs core migrations, opens the store, builds services (no
//! network); [`app`] mounts the admin API (A2-04 session layer), `POST /mcp`, shell layers.

pub mod account;
mod account_gate;
mod account_recovery;
mod account_sessions;
pub mod admin;
mod app_http;
pub mod audit;
pub mod auth;
pub mod boot;
mod boot_link;
pub mod budgets;
#[cfg(feature = "intake")] // W8-06 /build: lilith-pricing comes with intake
pub mod build_page;
#[cfg(feature = "intake")]
mod build_page_body;
#[cfg(feature = "intake")]
mod build_page_receipt;
pub mod costs;
pub mod crashguard;
mod crashguard_records;
mod crashguard_status;
pub mod downloads;
pub mod fonts;
pub mod heavy; // SEC1-HEAVY-BLOCKING: blocking pool + in-flight budget
pub mod hecate;
#[cfg(feature = "passphrase")]
mod hecate_sign_in;
mod hecate_ways;
pub mod mcp_host;
mod multipart;
mod nav_fields;
pub mod packs;
pub mod people;
pub mod perms;
mod plugin_caller;
pub mod plugins;
pub mod portal; // REL-18 client portal home
pub mod releases; // BETA-REL-01b: feature `releases`, off by default
pub mod settings;
pub mod setup;
#[cfg(feature = "content")]
pub mod site;
pub mod skin;
pub mod sms_wizard;
pub mod state;
pub mod ui;
pub mod vault_export; // BETA-SEC-V7: feature `vault-export`, off by default
pub mod wire;

use axum::{middleware::from_fn, middleware::from_fn_with_state, routing::get, Router};
pub use boot::{boot, BootOptions, Booted};
use lilith_auth::session::http::{layer, SessionState};
use lilith_kernel::plugins::ports::StoreAudit;
use lilith_vault::api::{router as vault_router, VaultApi};

/// The full app: kernel shell (`/healthz`, `/version`, `/assets`), `/health`, admin API, vault
/// (/admin/api), `/p/<id>` plugins (disabled: 404), `POST /mcp`, admin UI, site (fallback).
pub fn app(b: &Booted, assets: ui::Assets) -> Router {
    app_at(b, assets, None)
}

/// As [`app`]; `web` holds ui/kit/dist + vendor/ for the W6-06b Listen page (`None` = off).
pub fn app_at(b: &Booted, assets: ui::Assets, web: Option<&std::path::Path>) -> Router {
    let st = b.state.clone();
    let listen = wire::listen::routes(st.clone(), web);
    #[cfg(feature = "content")] // W1-11 site, built first: W7-04a previews through it
    let site = site::site(b).map_err(|e| eprintln!("lilithd: public site off: {e}"));
    #[cfg(not(feature = "content"))]
    let site: Result<(), ()> = Err(());
    let vault = VaultApi {
        vault: b.vault.clone(),
        audit: std::sync::Arc::new(StoreAudit(st.store.clone())),
        audit_on: audit::append_on,
        egress: b.egress.clone(),
        probes: std::sync::Arc::new(wire::vault_probes()),
    };
    let api = Router::new()
        .merge(auth::routes())
        .merge(setup::routes().merge(wire::invite_redeem::routes())) // OH-39
        .merge(admin::routes())
        .merge(account::routes())
        .merge(account_recovery::routes())
        .merge(hecate::routes())
        .merge(people::routes())
        .merge(fonts::routes())
        .merge(settings::routes())
        .merge(plugins::routes())
        .merge(costs::routes())
        .merge(budgets::routes())
        .merge(downloads::routes())
        .merge(vault_export::routes().merge(wire::agents::routes())) // BETA-SEC-V7, OH-38
        .merge(crashguard_status::routes(b.crash.clone()))
        .with_state(st.clone());
    let session = SessionState {
        store: st.store.clone(),
        sessions: st.sessions.clone(),
    };
    let guard = wire::anansi::build(&st.store);
    let held = wire::anansi_held::routes(
        st.clone(),
        lilith_anansi::Held::new(st.store.clone()),
        wire::anansi_held::release(&b.wiring),
    );
    #[cfg(feature = "intake")]
    let listen = listen.merge(build_page::routes(st.clone(), web));
    let routes = Router::new()
        .route("/health", get(|| async { "ok" }))
        .merge(api.merge(held))
        .merge(wire::pages::routes(b, site.as_ref().ok().cloned()))
        .merge(wire::search::routes(st.clone()).merge(sms_wizard::routes(st.clone()))) // W5-09b /admin/a2p (404 without sms)
        .merge(portal::routes(st.clone(), site.as_ref().ok().cloned())) // REL-18
        .merge(wire::members::routes(st.clone()).merge(wire::magic::routes(b))) // DD-16
        .merge(wire::tickets_gate::routes(b).merge(wire::hearth::routes(b))) // HEARTH-02
        .merge(wire::roadmap_votes::routes(st.clone())) // DS-61
        .merge(wire::onboarding::routes(st.clone())) // DS-64
        .merge(wire::readiness::routes(st.clone()).merge(wire::pay_stripe_routes::routes(b))) // DD-14, DD-12W
        .merge(releases::routes(b))
        .merge(wire::genart_routes::routes(b)) // G9-MOUNT (404 without genart)
        .merge(listen)
        .nest("/admin/api", vault_router(vault))
        .merge(st.plugins.router())
        .merge(ui::routes_gated(
            assets,
            b.loaded.config.display_name().to_string(), // DOGFOOD-09: <title> = title, not id
            admin::gate::has_shell(st.clone()),
            ui::Looks::new(st.store.clone()).ok(), // BETA-E2E-01b: admin wears the skin
        ))
        .layer(from_fn(app_http::fresh_csrf))
        .layer(from_fn(plugin_caller::layer)) // BETA-PL-05: the plugin gate's Caller
        .layer(from_fn_with_state(session, layer));
    #[cfg(all(feature = "content", feature = "tickets"))] // W7-05g: report page wears the site
    let routes = routes.layer(axum::Extension(wire::tickets_gate::tickets::page::Chrome(
        site.clone().ok(),
    )));
    // W3-06b: bot protection on the public POSTs (embedded policy; a parse failure is a bug).
    let routes = match guard {
        Ok(a) => wire::anansi::mount(routes, &a),
        Err(e) => {
            eprintln!("lilithd: anansi off: {e}");
            routes
        }
    };
    let routes = routes.merge(mcp_host::routes(b)); // W7-04e: Bearer only, no session layer
    app_http::finish(b, routes, site)
}
