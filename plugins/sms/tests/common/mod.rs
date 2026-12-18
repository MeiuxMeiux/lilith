//! Test rig: a temp-file store migrated with the plugin + ledger migrations (the same
//! runner a host uses), a hand-advanced clock, the in-memory fake provider and
//! "Nocturne" numbers. Never a real database, never egress.
#![allow(dead_code)]

pub mod a2p;
pub mod sealer;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use lilith_ledger::{ManualClock, StoreLedger};
use lilith_plugin_sms::{Config, FakeProvider, Outgoing, Sms, SmsPlugin, State, PLUGIN};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::Store;

/// 2026-11-21T10:00:00Z (outside the default 21:00-08:00 quiet window at UTC).
pub const NOW: u64 = 1_795_219_200_000 + 10 * 3_600_000;
pub const ACCOUNT: &str = "acct-nocturne";
pub const LABEL: &str = "lilith:nocturne:alerts";
pub const TO: &str = "+15550100001";
/// A fake webhook key for tests only (never a real secret).
pub const SECRET: &[u8] = b"nocturne-test-webhook-key";

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub fake: Arc<FakeProvider>,
    pub clock: Arc<AtomicU64>,
    pub ledger: StoreLedger,
    /// Random keys per rig: numbers are sealed and indexed under it.
    pub sealer: Arc<sealer::MemSealer>,
}

pub fn config() -> Config {
    Config {
        account: ACCOUNT.into(),
        day_cap: 3,
        ..Config::default()
    }
}

/// Migrated store, no ledger cap rows ($0: every send refused by the ledger).
pub fn rig_with(fake: FakeProvider) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("sms.sqlite3");
    let ms: Vec<Migration> = SmsPlugin
        .migrations()
        .iter()
        .map(|m| Migration::new(PLUGIN, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    lilith_ledger::install(&db).unwrap();
    let store = Store::open(&db).unwrap();
    let ledger = StoreLedger::with_clock(store.clone(), Arc::new(ManualClock::at(NOW)));
    Rig {
        dir,
        store,
        fake: Arc::new(fake),
        clock: Arc::new(AtomicU64::new(NOW)),
        ledger,
        sealer: Arc::new(sealer::MemSealer::new()),
    }
}

pub fn rig() -> Rig {
    rig_with(FakeProvider::new(ACCOUNT, &[LABEL]))
}

impl Rig {
    /// The store walled to `sms_`, as the host hands it to the plugin.
    pub fn walled(&self) -> lilith_store::PluginStore {
        lilith_store::PluginStore::new(self.store.clone(), "sms_").unwrap()
    }
    pub fn sms(&self, cfg: Config) -> Sms {
        let c = self.clock.clone();
        Sms::new(
            self.walled(),
            self.fake.clone(),
            Arc::new(self.ledger.clone()),
            self.sealer.clone(),
            cfg,
            Arc::new(move || c.load(Ordering::SeqCst)),
        )
    }
    /// A $10 month cap on the sms scope (fixture row, as the ledger notes advise).
    pub fn fund(&self) {
        self.store
            .write(|t| {
                t.execute(
                    "INSERT INTO ledger_caps (scope, period, cap_micros, set_ms, set_by)
                     VALUES ('sms:send', 'month', 10000000, 0, 'fixture')",
                    [],
                )
            })
            .unwrap();
    }
    /// Funded, state ok: a send goes through.
    pub fn ready(&self) -> Sms {
        self.fund();
        let s = self.sms(config());
        s.set_state(State::Ok, "test", "fixture").unwrap();
        s
    }
    pub fn advance(&self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
}

pub fn msg(key: &str) -> Outgoing {
    Outgoing {
        idem_key: key.into(),
        to: TO.into(),
        purpose: "alerts".into(),
        body: "Nocturne: your export is ready.".into(),
    }
}

pub fn params(from: &str, body: &str) -> Vec<(String, String)> {
    vec![("from".into(), from.into()), ("body".into(), body.into())]
}
