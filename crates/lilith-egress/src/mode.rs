//! Transport mode (live, replay, record) and the guarded reqwest client builder.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use reqwest::{redirect, Client, Url};

use crate::error::EgressError;
use crate::policy::Capability;
use crate::replay;
use crate::resolve::{Guarded, Lookup};
use crate::transport::{self, Request, Response};

/// Where responses come from.
#[derive(Debug)]
pub(crate) enum Mode {
    Live(Client),
    Replay(PathBuf),
    Record(Client, PathBuf),
}

/// Build the guarded client: our resolver only, no proxy, no auto-redirects, https only.
pub(crate) fn client(lookup: Arc<dyn Lookup>) -> Result<Client, EgressError> {
    Client::builder()
        .dns_resolver(Arc::new(Guarded(lookup)))
        .no_proxy()
        .redirect(redirect::Policy::none())
        .https_only(true)
        .connect_timeout(Duration::from_secs(5))
        .user_agent(concat!("lilith-egress/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| EgressError::Network(e.to_string()))
}

impl Mode {
    /// One hop; a live hop (send and body read) is bounded by `left`, the call's
    /// remaining deadline.
    pub(crate) async fn hop(
        &self,
        cap: &Capability,
        req: &Request,
        url: &Url,
        left: Duration,
        sent: &mut bool,
    ) -> Result<Response, EgressError> {
        match self {
            Mode::Replay(dir) => {
                replay::load(dir, req.method.as_str(), url.as_str(), cap.max_bytes)
            }
            Mode::Live(c) => {
                *sent = true;
                transport::live(c, req, url, cap, left).await
            }
            Mode::Record(c, dir) => {
                *sent = true;
                let resp = transport::live(c, req, url, cap, left).await?;
                replay::record(dir, req, &resp)?;
                Ok(resp)
            }
        }
    }
}
