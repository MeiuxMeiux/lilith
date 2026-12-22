//! Boot: config (K1-01) -> data dir -> migrations -> store -> services. No network.
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use lilith_auth::session::{Policy, Sessions};
use lilith_auth::webauthn::{self, Passkeys, SystemClock};
use lilith_auth::{agent, devices, rbac, session, setup, setup::Setup};
use lilith_kernel::config::{self, Loaded};
use lilith_kernel::plugins::{FileMigrator, Plugins};
use lilith_ledger::StoreLedger;
use lilith_sdk::Plugin;
use lilith_store::{migrate, Store};
use lilith_vault::{MasterKey, Vault};

pub use crate::boot_link::{boot, boot_local_dev, NotLoopback};
use crate::boot_link::{first_link, passkey_config};
use crate::state::AppState;

/// How to boot. `listen` shapes the passkey origin with no domain (or in local dev).
#[derive(Debug, Clone)]
pub struct BootOptions {
    pub config: PathBuf,
    pub listen: String,
    /// Recorded egress fixtures (tests); `None` = live egress (still no call at boot).
    pub egress_fixtures: Option<PathBuf>,
    /// Built admin shell (`ui/admin/shell/dist`); missing dir = no UI assets.
    pub ui_dist: PathBuf,
}

/// A booted server: the services and, on an empty install, the setup link to print once.
#[derive(Debug)]
pub struct Booted {
    pub state: AppState,
    pub vault: Arc<Vault>,
    pub egress: Arc<lilith_egress::Egress>,
    /// The plugin host job runners use (attached; tests compose through it).
    pub wiring: crate::wire::Wiring,
    pub loaded: Loaded,
    pub setup_link: Option<String>,
    /// W4-05d publish -> IndexNow queue; the site attaches egress to it.
    pub index: crate::wire::Index,
    /// W6-03b: this start's boot record; `crash.clean()` on a clean stop, `.safe` = safe mode.
    pub crash: crate::crashguard::Guard,
    /// W7-04e: what `POST /mcp` binds (kernel + enabled plugin tools).
    pub mcp: crate::mcp_host::Mcp,
}

/// Every core migration, in dependency order (all additive, K1-03 runner).
pub fn migrations() -> Result<Vec<migrate::Migration>, String> {
    let s = |e: migrate::Error| e.to_string();
    let mut m = rbac::migrations().map_err(s)?;
    m.extend(session::migrations().map_err(s)?);
    m.extend(webauthn::migrations().map_err(s)?);
    m.extend(devices::migrations().map_err(s)?);
    m.extend(setup::migrations().map_err(s)?);
    m.extend(lilith_auth::hecate::migrations().map_err(s)?);
    m.extend(agent::migrations().map_err(s)?);
    m.extend(crate::wire::magic::member_migrations()?); // members, DD-16 links, app handoffs
    m.extend(lilith_vault::migrations());
    m.push(lilith_kernel::audit::migration().map_err(s)?);
    m.extend(lilith_ledger::migrations());
    m.extend(lilith_kernel::jobs::migrations().map_err(|e| format!("{e:?}"))?);
    m.push(lilith_kernel::packs::migration().map_err(s)?);
    m.push(crate::settings::migration().map_err(s)?);
    m.extend(crate::skin::migrations().map_err(s)?);
    m.extend(lilith_anansi::migrations().map_err(s)?);
    m.push(crate::admin::landing_migration().map_err(s)?);
    m.push(crate::fonts::db::migration().map_err(s)?);
    Ok(m)
}

/// Boot against `env`; `dev` = DOGFOOD-10 local origin (only via [`boot_local_dev`]).
pub(crate) fn boot_as<I>(o: &BootOptions, env: I, dev: bool) -> Result<Booted, String>
where
    I: IntoIterator<Item = (OsString, OsString)>,
{
    let env: Vec<_> = env.into_iter().collect();
    let loaded = config::load_with_env(&o.config, env.clone()).map_err(|e| e.to_string())?;
    loaded.data.ensure().map_err(|e| format!("data dir: {e}"))?;
    crate::wire::anansi::set_proxies(&loaded.config.trusted_proxies)?; // before any limiter
    let crash = crate::crashguard::start(loaded.data.root(), &env)?;
    let db = loaded.data.database();
    migrate::run(&db, &migrations()?).map_err(|e| e.to_string())?;
    let store = Store::open(&db).map_err(|e| e.to_string())?;
    let clock = Arc::new(SystemClock);
    let pk = passkey_config(&loaded, &o.listen, dev)?; // one config: Passkeys + AppState.origin
    let passkeys = Passkeys::new(&pk, clock.clone()).map_err(|e| e.to_string())?;
    let sessions = Sessions::new(Policy::default(), clock.clone());
    let devices = devices::Devices::new(passkeys.clone(), sessions.clone(), clock.clone());
    let setup = Setup::new(passkeys.clone(), clock);
    let ledger = Arc::new(StoreLedger::new(store.clone()));
    let (wiring, readiness) = (crate::wire::Wiring::default(), Default::default()); // DD-14
    #[cfg(feature = "content")]
    let index = crate::site::publish::IndexQueue::new(store.clone());
    #[cfg(not(feature = "content"))]
    let index = ();
    let (listen, ses) = (&o.listen, (&sessions, &readiness));
    let compiled: Vec<Arc<dyn Plugin>> = crash.filter(crate::wire::compiled(
        &store, &loaded, listen, &wiring, ses, &ledger, &index,
    ));
    let (plugins, warns) =
        Plugins::load(store.clone(), Box::new(FileMigrator(db)), compiled.clone())
            .map_err(|e| e.to_string())?;
    let plugins = crate::wire::perms::attach(plugins, &store); // + boot perm sync
    for w in warns {
        eprintln!("lilithd: plugin warning: {w:?}");
    }
    let master = MasterKey::load_or_create(loaded.data.root()).map_err(|e| e.to_string())?;
    let vault = Arc::new(Vault::open(store.clone(), master.0).map_err(|e| e.to_string())?);
    let fixtures = o.egress_fixtures.as_ref();
    let egress = Arc::new(crate::wire::egress(fixtures, ledger.clone())?);
    let host = crate::wire::host(&store, loaded.data.root(), fixtures, ledger.clone())?;
    let plugins = Arc::new(plugins);
    let src = crate::mcp_host::HostSrc::new(loaded.data.root(), fixtures, ledger.clone());
    let mcp = crate::mcp_host::bind(&store, src, &plugins, &compiled, &index)?;
    wiring.attach(&plugins, host);
    crate::wire::spawn_ticker(plugins.clone(), crate::wire::queue(&store));
    let setup_link = first_link(&setup, &store, &loaded, &o.listen, dev)?;
    let state = AppState {
        store,
        product: loaded.config.name.clone(),
        title: loaded.config.display_name().to_string(),
        slug: loaded.config.slug.clone(),
        sessions,
        passkeys,
        devices,
        setup,
        ledger,
        plugins: plugins.clone(),
        compiled: Arc::new(compiled),
        packs: Arc::new(crate::packs::installer(loaded.data.root())?),
        heavy: crate::heavy::Budget::default(),
        data: loaded.data.root().to_path_buf(),
        origin: pk.origin.as_str().trim_end_matches('/').to_string(),
        readiness,
    };
    crate::wire::magic::seed_boot(&state); // DD-16 staff roles (after plugin perms register)
    Ok(Booted {
        state,
        vault,
        egress,
        wiring,
        loaded,
        setup_link,
        index,
        crash,
        mcp,
    })
}
