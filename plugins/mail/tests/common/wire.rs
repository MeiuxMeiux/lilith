//! The recording last hop and the in-memory audit sink used by [`super::Fx`].

use std::sync::Mutex;

use lilith_egress::Request;
use lilith_kernel::plugins::ports::{EgressHttp, Wire, WireFuture};
use lilith_sdk::caps::AuditSink;
use lilith_store::Store;

use super::TOKEN;

pub type Hook = Box<dyn Fn(usize, &Store) + Send + Sync>;

/// What reached the wire. Secret headers keep only (header, ref name, value == TOKEN).
#[derive(Debug, Clone)]
pub struct Seen {
    pub method: String,
    pub capability: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub secrets: Vec<(String, String, bool)>,
}

/// Last hop after the secret swap: records a redacted [`Seen`], then forwards to egress.
pub struct Recorder {
    pub inner: EgressHttp,
    pub seen: Mutex<Vec<Seen>>,
    pub store: Store,
    pub after: Mutex<Option<Hook>>,
}

impl Wire for Recorder {
    fn wire(&self, req: Request) -> WireFuture<'_> {
        let secrets = req.secrets().iter();
        let secrets =
            secrets.map(|s| (s.header().into(), s.ref_name().into(), s.expose() == TOKEN));
        let seen = Seen {
            method: req.method.to_string(),
            capability: req.capability.clone(),
            url: req.url.clone(),
            headers: req.headers.clone(),
            body: req.body.clone(),
            secrets: secrets.collect(),
        };
        let n = {
            let mut all = self.seen.lock().unwrap();
            all.push(seen);
            all.len()
        };
        Box::pin(async move {
            let r = self.inner.wire(req).await;
            if let Some(h) = self.after.lock().unwrap().as_ref() {
                h(n, &self.store);
            }
            r
        })
    }
}

/// Audit rows kept in memory so tests can scan them.
#[derive(Default)]
pub struct VecAudit(pub Mutex<Vec<String>>);

impl AuditSink for VecAudit {
    fn append(&self, actor: &str, action: &str, target: &str, data: &str) -> Result<(), String> {
        let row = format!("{actor}|{action}|{target}|{data}");
        self.0.lock().unwrap().push(row);
        Ok(())
    }
}
