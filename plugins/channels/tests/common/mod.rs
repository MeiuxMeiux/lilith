//! Test rig: a temp-file store migrated through lilith-store's runner, walled to
//! `channels_` like the host does, a toy sealer, and a hand clock.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_channels::{
    Caps, ChannelsPlugin, Loopback, Msg, Outbox, Peer, Registry, Reply, Seal, Worker, PLUGIN,
};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{PluginStore, Store};

pub const NOW: i64 = 1_795_255_200_000;

/// Toy sealer (XOR + tag): enough to prove nothing is stored in the clear.
pub struct Toy;
impl Seal for Toy {
    fn seal(&self, p: &[u8]) -> Result<Vec<u8>, String> {
        Ok([
            b"S1".as_slice(),
            &p.iter().map(|b| b ^ 0x5A).collect::<Vec<_>>(),
        ]
        .concat())
    }
    fn open(&self, s: &[u8]) -> Result<Vec<u8>, String> {
        let body = s.strip_prefix(b"S1").ok_or("bad tag")?;
        Ok(body.iter().map(|b| b ^ 0x5A).collect())
    }
}

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub outbox: Outbox,
    pub clock: Arc<AtomicI64>,
}

impl Rig {
    pub fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("channels.sqlite3");
    let ms: Vec<Migration> = ChannelsPlugin
        .migrations()
        .iter()
        .map(|m| Migration::new(PLUGIN, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let clock = Arc::new(AtomicI64::new(NOW));
    let c = clock.clone();
    let walled = PluginStore::new(store.clone(), "channels_").unwrap();
    let outbox = Outbox::new(
        walled,
        Arc::new(Toy),
        Arc::new(move || c.load(Ordering::SeqCst)),
    );
    Rig {
        dir,
        store,
        outbox,
        clock,
    }
}

pub fn msg(text: &str) -> Msg {
    let reply = Reply {
        text: text.into(),
        choices: vec!["Yes".into(), "No".into()],
        ..Reply::default()
    };
    Msg {
        channel: "loopback".into(),
        to: Peer {
            id: "+15550100".into(),
            group: false,
        },
        reply,
        delay_ms: 0,
    }
}

pub fn worker(r: &Rig, caps: Caps) -> (Worker, Arc<Loopback>) {
    let lb = Arc::new(Loopback::new("loopback", caps));
    let w = Worker::new(r.outbox.clone(), Registry::default().with(lb.clone()));
    (w, lb)
}

pub fn status(r: &Rig) -> Vec<String> {
    r.outbox
        .rows()
        .unwrap()
        .into_iter()
        .map(|v| v.status)
        .collect()
}
