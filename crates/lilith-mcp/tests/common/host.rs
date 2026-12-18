//! Kernel host rig: the base rig plus the audit chain, the vault, the kernel plugin
//! registry (Nocturne notes + mail), plugin tools bound through `caps::Ctx`, and a
//! server whose audit is the kernel's hash chain.

use std::sync::Arc;

use lilith_egress::{Egress, Registry as EgressReg, ZeroCap};
use lilith_kernel::mcp::{bind_plugin_tools, KernelAudit};
use lilith_kernel::plugins::ports::{Buckets, EgressHttp, Host, StoreAudit, VaultSecrets};
use lilith_kernel::plugins::{FileMigrator, Plugins};
use lilith_mcp::{Registry, Server};
use lilith_sdk::Plugin;
use lilith_store::migrate;
use lilith_vault::{MasterKey, Vault};
use zeroize::Zeroizing;

use super::host_fx::{handlers, Fixture, MAIL};
use super::{notes, rig, Quiet, Rig};

pub struct HostRig {
    pub rig: Rig,
    pub plugins: Arc<Plugins>,
    pub host: Arc<Host>,
    pub sources: Vec<Arc<dyn Plugin>>,
}

pub fn host_rig() -> HostRig {
    let rig = rig();
    let mut ms = vec![lilith_kernel::audit::migration().unwrap()];
    ms.extend(lilith_vault::migrations());
    migrate::run(&rig.path, &ms).unwrap();
    let tools: &'static [&'static str] = &["notes.add", "notes.peek"];
    let mail_sql = "CREATE TABLE IF NOT EXISTS nocturne_mail_items (id INTEGER PRIMARY KEY)";
    let sources: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(Fixture(
            include_str!("../fixtures/plugin.toml"),
            notes::V1,
            tools,
        )),
        Arc::new(Fixture(MAIL, mail_sql, &[])),
    ];
    let m = Box::new(FileMigrator(rig.path.clone()));
    let (plugins, _) = Plugins::load(rig.store.clone(), m, sources.clone()).unwrap();
    plugins.enable(notes::ID).unwrap();
    plugins.enable("nocturne-mail").unwrap();
    let master = MasterKey::load_or_create(rig.dir.path()).unwrap().0;
    let fixtures = rig.dir.path().join("fixtures");
    std::fs::create_dir(&fixtures).unwrap();
    let host = Host {
        audit: StoreAudit(rig.store.clone()),
        secrets: VaultSecrets(Vault::open(rig.store.clone(), master).unwrap()),
        egress: EgressHttp(Egress::replay(
            EgressReg::new(),
            Arc::new(ZeroCap),
            fixtures,
        )),
        buckets: Buckets::default(),
    };
    #[rustfmt::skip]
    return HostRig { rig, plugins: Arc::new(plugins), host: Arc::new(host), sources };
}

impl HostRig {
    /// Kernel tools plus the notes plugin tools bound through `caps::Ctx`.
    pub fn registry(&self) -> Registry {
        let mut reg = Registry::kernel().unwrap();
        bind_plugin_tools(
            &mut reg,
            &self.plugins,
            &self.host,
            &self.sources,
            handlers(),
        )
        .unwrap();
        reg
    }

    /// A server whose audit is the kernel hash chain.
    pub fn server(&self, token: &str) -> Server {
        let (store, ag) = (self.rig.store.clone(), self.rig.agents.clone());
        let audit = Box::new(KernelAudit(store.clone()));
        let tok = Zeroizing::new(token.to_string());
        Server::new(self.registry(), store, ag, Box::new(Quiet), audit, tok)
    }

    /// `(actor, action, target, data)` of every audit row, oldest first.
    pub fn audit_rows(&self) -> Vec<(String, String, String, String)> {
        let sql = "SELECT actor, action, target, data FROM audit_log ORDER BY seq";
        self.rig.store.read(|c| c.all(sql, [])).unwrap()
    }

    pub fn notes_count(&self) -> i64 {
        let sql = "SELECT COUNT(*) FROM nocturne_notes_items";
        self.rig.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
    }
}
