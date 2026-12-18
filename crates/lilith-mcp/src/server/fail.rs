//! SEC-ML M9: internal failures (store, audit, a panicking tool) reach the agent as a
//! generic `internal` error plus a request id; the detail goes to [`Audit::internal`]
//! (the kernel host sends it to tracing), never into the reply.

use std::panic::{catch_unwind, AssertUnwindSafe};

use lilith_store::Ulid;
use serde_json::{json, Value};

use super::{Audit, Server};
use crate::rpc;

type Reply = Result<Value, (i64, String)>;

impl Server {
    /// Run one method; a panic becomes an internal error (its text stays server-side).
    pub(super) fn guarded(&self, f: impl FnOnce() -> Reply) -> Reply {
        catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|p| {
            let what = p
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "non-text payload".into());
            Err((rpc::INTERNAL, format!("panic: {what}")))
        })
    }

    /// The generic internal reply for `id`; the detail is logged under the request id.
    pub(super) fn internal(&self, id: Value, detail: &str) -> String {
        let request = self
            .origin
            .0
            .clone()
            .unwrap_or_else(|| Ulid::new().to_string());
        Audit::internal(self.audit.as_ref(), &request, detail);
        generic(id, &request)
    }

    /// Forget this request's verified scopes: the next line verifies live again.
    pub(super) fn reset(&self) {
        self.gates.lock().unwrap_or_else(|p| p.into_inner()).clear();
    }
}

/// `{"error":{"code":-32603,"message":"internal","data":{"error":"internal","request":..}}}`.
pub fn generic(id: Value, request: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": rpc::INTERNAL, "message": "internal",
                  "data": {"error": "internal", "request": request}}
    })
    .to_string()
}
