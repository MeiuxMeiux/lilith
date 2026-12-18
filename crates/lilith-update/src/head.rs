//! Post-release HEAD check: after a release, every download URL must answer 2xx to a
//! HEAD with the manifest's size. Catches a bucket token that 403s or a stale fallback.
//! All HTTP goes through lilith-egress under [`CAPABILITY`].

use lilith_egress::{Egress, Method, Request};

use crate::Manifest;

/// The egress capability for release downloads (allowlist the release host on it).
pub const CAPABILITY: &str = "update";

/// One download's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub url: String,
    /// HTTP status, or 0 when the request was refused or failed.
    pub status: u16,
    /// `None` when the download is fine; otherwise what is wrong.
    pub problem: Option<String>,
}

/// HEAD every asset in `m`. Returns one [`Head`] per asset, in manifest order.
pub async fn check(egress: &Egress, m: &Manifest) -> Vec<Head> {
    let mut out = Vec::with_capacity(m.assets.len());
    for a in &m.assets {
        let mut req = Request::get(CAPABILITY, &a.url);
        req.method = Method::HEAD;
        let (status, problem) = match egress.send(req).await {
            Err(e) => (0, Some(format!("request failed: {e}"))),
            Ok(r) if !(200..300).contains(&r.status) => {
                (r.status, Some(format!("status {}", r.status)))
            }
            Ok(r) => {
                let len = r
                    .header("content-length")
                    .and_then(|v| v.parse::<u64>().ok());
                match len {
                    Some(n) if n == a.size => (r.status, None),
                    Some(n) => (
                        r.status,
                        Some(format!("size {n}, manifest says {}", a.size)),
                    ),
                    None => (r.status, Some("no content-length".to_string())),
                }
            }
        };
        out.push(Head {
            url: a.url.clone(),
            status,
            problem,
        });
    }
    out
}

/// True when every download answered fine.
pub fn all_ok(heads: &[Head]) -> bool {
    !heads.is_empty() && heads.iter().all(|h| h.problem.is_none())
}
