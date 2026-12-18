//! W7-04d MCP rig (tests/mcp_*.rs: `mod mcp_rig;`): temp-dir db with auth,
//! audit chain, vault and the content plugin (kernel `Plugins`, enabled), the content
//! tools bound through `caps::Ctx`, admin-minted agent tokens, the kernel audit.
#![allow(dead_code)]

pub mod ask;

use std::sync::Arc;

use lilith_auth::agent::{self, Agents, Minted, Scope};
use lilith_auth::session::{Policy, Sessions};
use lilith_auth::webauthn::{ManualClock, SignIn};
use lilith_auth::{rbac, session, webauthn};
use lilith_egress::{Egress, Registry as EgressReg, ZeroCap};
use lilith_kernel::mcp::{bind_plugin_tools, KernelAudit};
use lilith_kernel::plugins::ports::{Buckets, EgressHttp, Host, StoreAudit, VaultSecrets};
use lilith_kernel::plugins::{FileMigrator, Plugins};
use lilith_mcp::{Registry, Server};
use lilith_plugin_content::tree::Observer;
use lilith_plugin_content::{mcp, Clock, Content, Kind, Node, Tree};
use lilith_sdk::Plugin;
use lilith_store::{migrate, Conn, Store, Ulid};
use lilith_vault::{MasterKey, Vault};
use zeroize::Zeroizing;

pub const T0: i64 = 1_790_000_000_000;
const DAY: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug)]
pub struct Quiet;

impl rbac::AuditHook for Quiet {
    fn record(&self, _c: &Conn<'_>, _e: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

impl agent::AuditHook for Quiet {
    fn record(&self, _c: &Conn<'_>, _e: &agent::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

#[allow(missing_debug_implementations)]
pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub agents: Agents,
    pub admin: Ulid,
    pub tree: Tree,
    plugins: Arc<Plugins>,
    host: Arc<Host>,
    sources: Vec<Arc<dyn Plugin>>,
}

pub fn content_clock() -> Clock {
    Arc::new(|| T0)
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(webauthn::migrations().unwrap());
    migs.extend(session::migrations().unwrap());
    migs.extend(agent::migrations().unwrap());
    migs.push(lilith_kernel::audit::migration().unwrap());
    migs.extend(lilith_vault::migrations());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let admin = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &Quiet, "Nocturne Owner")?;
        rbac::create_user(c, &Quiet, o, "Nocturne Admin", "admin")
    })
    .unwrap();
    let sources: Vec<Arc<dyn Plugin>> = vec![Arc::new(Content::default())];
    let m = Box::new(FileMigrator(path.clone()));
    let (plugins, _) = Plugins::load(store.clone(), m, sources.clone()).unwrap();
    plugins.enable("content").unwrap();
    let master = MasterKey::load_or_create(dir.path()).unwrap().0;
    let fixtures = dir.path().join("fixtures");
    std::fs::create_dir(&fixtures).unwrap();
    let egress = Egress::replay(EgressReg::new(), Arc::new(ZeroCap), fixtures);
    let host = Host {
        audit: StoreAudit(store.clone()),
        secrets: VaultSecrets(Vault::open(store.clone(), master).unwrap()),
        egress: EgressHttp(egress),
        buckets: Buckets::default(),
    };
    let clock = ManualClock::at(T0);
    let agents = Agents::new(Arc::new(clock.clone()));
    let tree = Tree::new(store.clone(), content_clock());
    #[rustfmt::skip]
    return Rig { dir, store, clock, agents, admin, tree, plugins: Arc::new(plugins), host: Arc::new(host), sources };
}

impl Rig {
    /// The admin signs in, steps up, and mints `scopes` for a day.
    pub fn mint(&self, scopes: &[Scope]) -> Minted {
        let s = Sessions::new(Policy::default(), Arc::new(self.clock.clone()));
        let who = || SignIn {
            user: self.admin,
            passkey: Ulid::new(),
        };
        let issued = s.sign_in(&self.store, who(), "Nocturne", None).unwrap();
        let up = s.step_up(&self.store, &issued.token, who()).unwrap();
        let session = s.resolve(&self.store, &up.token).unwrap();
        let name = "Nocturne bot";
        self.agents
            .mint(&self.store, &Quiet, &session, name, scopes, DAY)
            .unwrap()
    }

    /// Kernel tools plus the content tools; audit = the kernel hash chain.
    pub fn server(&self, scopes: &[Scope]) -> Server {
        self.server_with(&self.mint(scopes))
    }

    /// [`Rig::server`] for an already minted token.
    pub fn server_with(&self, m: &Minted) -> Server {
        self.server_obs(m, None)
    }

    /// [`Rig::server_with`] whose `pages.set_status` reports publishes to `on_publish`.
    pub fn server_obs(&self, m: &Minted, on_publish: Option<Observer>) -> Server {
        let mut reg = Registry::kernel().unwrap();
        let tools = mcp::tools(content_clock(), on_publish);
        bind_plugin_tools(&mut reg, &self.plugins, &self.host, &self.sources, tools).unwrap();
        let (tok, store) = (Zeroizing::new(m.token.clone()), self.store.clone());
        let audit = Box::new(KernelAudit(store.clone()));
        #[rustfmt::skip]
        return Server::new(reg, store, self.agents.clone(), Box::new(Quiet), audit, tok);
    }

    pub fn page(&self, slug: &str) -> Node {
        self.tree.create(None, Kind::Page, slug, slug).unwrap()
    }

    /// `(actor, action, target, data)` of every audit row, oldest first.
    pub fn audit_rows(&self) -> Vec<(String, String, String, String)> {
        let sql = "SELECT actor, action, target, data FROM audit_log ORDER BY seq";
        self.store.read(|c| c.all(sql, [])).unwrap()
    }

    pub fn revs(&self, id: &str) -> i64 {
        let sql = "SELECT COUNT(*) FROM content_revisions WHERE node_id = ?1";
        self.store.read(|c| c.one::<(i64,)>(sql, [id])).unwrap().0
    }
}
