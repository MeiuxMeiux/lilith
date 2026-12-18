//! Mailbox test harness: the mail Fx plus an in-memory `mail_files` bucket, the product
//! domain set to nocturne.example, and three addresses (bookings: inbox, press: both,
//! info: catch-all). Deliveries are recorded Postmark inbound payloads (fixtures/boxes).
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::Mutex;

use lilith_sdk::caps::{BucketPort, Ctx, EgressPort, Grants, HttpFuture, HttpRequest, Ports};
use lilith_sdk::{Manifest, Plugin};
use lilith_vault::SecretHandle;
use mail::hooks::{inbound, Reply};

use crate::common::{Fx, NOW};

/// Bucket port holding only `mail_files`, in memory.
#[derive(Default)]
pub struct Files(pub Mutex<BTreeMap<String, Vec<u8>>>);

impl BucketPort for Files {
    fn put(&self, b: &str, k: &str, bytes: &[u8]) -> Result<(), String> {
        (b == "mail_files").then_some(()).ok_or("no bucket")?;
        self.0.lock().unwrap().insert(k.into(), bytes.to_vec());
        Ok(())
    }
    fn get(&self, _: &str, k: &str) -> Result<Vec<u8>, String> {
        self.0
            .lock()
            .unwrap()
            .get(k)
            .cloned()
            .ok_or("missing".into())
    }
    fn head(&self, _: &str, k: &str) -> Result<Option<u64>, String> {
        Ok(self.0.lock().unwrap().get(k).map(|v| v.len() as u64))
    }
}

/// Inbound never sends: every egress call is refused.
pub struct NoEgress;

impl EgressPort for NoEgress {
    fn send(&self, _: HttpRequest) -> HttpFuture<'_> {
        Box::pin(async { Err("no egress in mailbox tests".to_string()) })
    }
}

pub struct Bx {
    pub fx: Fx,
    pub files: Files,
    grants: Grants,
}

/// One recorded payload by file name.
pub fn fixture(name: &str) -> serde_json::Value {
    let p = format!("{}/tests/fixtures/boxes/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

impl Bx {
    pub fn new() -> Self {
        let (m, _) = Manifest::parse(mail::Mail::default().manifest()).unwrap();
        let bx = Self {
            fx: Fx::new(),
            files: Files::default(),
            grants: Grants::from_manifest(&m).unwrap(),
        };
        bx.sql(
            "INSERT INTO mail_settings (key, value, updated_ms)
             VALUES ('boxes.domain', 'Nocturne.Example', 0)",
        );
        bx.sql(
            "INSERT INTO mail_addresses (local_part, display_name, mode, is_catch_all,
                created_ms, updated_ms) VALUES ('bookings', 'Bookings', 'inbox', 0, 0, 0),
                ('press', 'Press', 'both', 0, 0, 0), ('info', 'Info', 'inbox', 1, 0, 0)",
        );
        bx
    }

    pub fn ctx(&self) -> Ctx<'_, SecretHandle> {
        let ports = Ports {
            audit: self.fx.audit,
            secrets: self.fx.secrets,
            egress: &NoEgress,
            buckets: &self.files,
        };
        Ctx::new(self.grants.clone(), &self.fx.store, ports)
    }

    pub fn sql(&self, q: &str) {
        self.fx.store.write(|c| c.execute(q, [])).unwrap();
    }

    /// Deliver one fixture `dt` ms after NOW.
    pub fn post(&self, name: &str, dt: i64) -> Reply {
        inbound::store(&self.ctx(), &fixture(name), NOW + dt).unwrap()
    }

    pub fn rows<T: lilith_store::FromRow>(&self, q: &str) -> Vec<T> {
        self.fx.store.read(|c| c.all(q, [])).unwrap()
    }

    /// (address local part, plus tag, thread id) per message, oldest first.
    pub fn routed(&self) -> Vec<(String, String, i64)> {
        self.rows(
            "SELECT a.local_part, m.plus_tag, m.thread_id FROM mail_messages m
             JOIN mail_addresses a ON a.id = m.address_id ORDER BY m.id",
        )
    }
}
