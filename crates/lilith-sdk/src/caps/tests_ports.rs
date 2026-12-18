//! Test adapters: real `lilith-egress` (replay) and `lilith-storage` behind the ports.

use std::collections::BTreeMap;

use lilith_egress::{Egress, Request};
use lilith_storage::{LocalStore, ObjectKey, ObjectStore};

use crate::caps::{BucketPort, EgressPort, HttpFuture, HttpRequest, HttpResponse};

impl EgressPort for Egress {
    fn send(&self, req: HttpRequest) -> HttpFuture<'_> {
        Box::pin(async move {
            let mut r = Request::get(&req.capability, &req.url);
            r.headers = req.headers;
            r.method = req.method.parse().map_err(|_| "bad method".to_string())?;
            r.body = req.body;
            let resp = Egress::send(self, r).await.map_err(|e| e.to_string())?;
            Ok(HttpResponse {
                status: resp.status,
                headers: resp.headers,
                body: resp.body,
            })
        })
    }
}

/// Every bucket the host has; a plugin reaches one only through its grants.
pub(super) struct Buckets(pub BTreeMap<String, LocalStore>);
impl Buckets {
    fn of(&self, b: &str) -> Result<&LocalStore, String> {
        self.0.get(b).ok_or_else(|| format!("no bucket {b}"))
    }
}
fn key(k: &str) -> Result<ObjectKey, String> {
    ObjectKey::parse(k).map_err(|e| e.to_string())
}
impl BucketPort for Buckets {
    fn put(&self, b: &str, k: &str, bytes: &[u8]) -> Result<(), String> {
        let s = self.of(b)?;
        s.put(&key(k)?, bytes)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    fn get(&self, b: &str, k: &str) -> Result<Vec<u8>, String> {
        self.of(b)?.get(&key(k)?).map_err(|e| e.to_string())
    }
    fn head(&self, b: &str, k: &str) -> Result<Option<u64>, String> {
        let m = self.of(b)?.head(&key(k)?).map_err(|e| e.to_string())?;
        Ok(m.map(|m| m.size))
    }
}
