//! Every doctor-web request goes through lilith-egress under capability `doctor:web`,
//! built per request for exactly the target's host (plus its www/apex twin, for the
//! common redirect). Egress keeps https only, the private-address guard, timeouts and
//! the byte cap. `LILITH_DOCTOR_WEB_REPLAY=<dir>` swaps the network for recorded
//! fixtures (tests); it can only read files, never reach a host.

use lilith_egress::{
    Capability, Egress, EgressError, Method, Registry, Request, Response, ZeroCap,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use url::Url;

pub const CAP: &str = "doctor:web";
/// Body cap for any one response (page, image, dotfile probe).
pub const MAX_BYTES: u64 = 5 * 1024 * 1024;
pub const REPLAY_ENV: &str = "LILITH_DOCTOR_WEB_REPLAY";

pub struct Fetcher {
    replay: Option<PathBuf>,
    rt: tokio::runtime::Runtime,
}

impl Fetcher {
    pub fn from_env() -> std::io::Result<Self> {
        let replay = std::env::var_os(REPLAY_ENV).map(PathBuf::from);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        Ok(Fetcher { replay, rt })
    }

    pub fn get(&self, url: &Url) -> Result<Response, EgressError> {
        self.send(Method::GET, url)
    }

    /// HEAD, falling back to a capped GET when the server refuses HEAD.
    pub fn head_or_get(&self, url: &Url) -> Result<Response, EgressError> {
        let r = self.send(Method::HEAD, url)?;
        match r.status {
            405 | 501 => self.get(url),
            _ => Ok(r),
        }
    }

    fn send(&self, method: Method, url: &Url) -> Result<Response, EgressError> {
        let host = url
            .host_str()
            .ok_or_else(|| EgressError::BadUrl("no host".into()))?;
        let twin = match host.strip_prefix("www.") {
            Some(apex) => apex.to_string(),
            None => format!("www.{host}"),
        };
        let hosts: Vec<String> = [host.to_string(), twin]
            .into_iter()
            .map(|h| url.port().map_or(h.clone(), |p| format!("{h}:{p}")))
            .collect();
        let refs: Vec<&str> = hosts.iter().map(String::as_str).collect();
        let cap = Capability::new(CAP, &refs)
            .max_bytes(MAX_BYTES)
            .timeout(Duration::from_secs(10));
        let reg = Registry::new().with(cap);
        let eg = match &self.replay {
            Some(dir) => Egress::replay(reg, Arc::new(ZeroCap), dir.clone()),
            None => Egress::live(reg, Arc::new(ZeroCap))?,
        };
        let mut req = Request::get(CAP, url.as_str());
        req.method = method;
        self.rt.block_on(eg.send(req))
    }
}
