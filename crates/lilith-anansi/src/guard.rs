//! Steps 2 to 6 as one synchronous, testable judgement over parsed form fields. The
//! layer adds the size cap before and the outcome after.

use crate::{route::Route, score, Held, PolicySet, Proxies, Scored, Tokens, Verdict};
use lilith_kernel::limits::{Clock, Hashed, Salt};
use std::{collections::HashMap, net::IpAddr, sync::Arc};

/// The judgement on one submission (after the size cap).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Hand to the handler with this verdict (Ham or Suspect).
    Pass(Verdict),
    /// Spam: hold for review, answer a fake success.
    Hold(Scored),
    /// A trap fired: answer a fake success, keep nothing.
    Fake,
    /// Over a rate cap: 429, retry after this many ms.
    Limited(u64),
}

pub(crate) struct Inner {
    pub(crate) routes: HashMap<String, Route>,
    pub(crate) proxies: Proxies,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) held: Held,
    salt: Salt,
    global_key: Hashed,
}

/// The guard; clones share state.
#[derive(Clone)]
pub struct Anansi(pub(crate) Arc<Inner>);

impl Anansi {
    /// Build from a policy set. `salt` keys every hash and MAC; `held` is the inbox.
    pub fn new(
        set: &PolicySet,
        salt: Salt,
        clock: Arc<dyn Clock>,
        held: Held,
    ) -> Result<Self, crate::Error> {
        let proxies = Proxies::parse(&set.trusted_proxies).map_err(|e| crate::Error::Proxy(e.0))?;
        let routes = set
            .routes
            .iter()
            .map(|(path, p)| (path.clone(), Route::new(p, &salt, &clock)))
            .collect();
        let global_key = salt.hash_account("anansi:global");
        let inner = Inner {
            routes,
            proxies,
            clock,
            held,
            salt,
            global_key,
        };
        Ok(Self(Arc::new(inner)))
    }

    /// Tokens for rendering the form at `route`; `None` if the route is not guarded.
    pub fn issue(&self, route: &str) -> Option<Tokens> {
        self.0.routes.get(route).map(Route::issue)
    }

    /// The client for a request from `peer` carrying `forwarded` (`X-Forwarded-For`),
    /// under this set's trusted-proxy rule.
    pub fn client(&self, peer: IpAddr, forwarded: Option<&str>) -> IpAddr {
        self.0.proxies.client(peer, forwarded)
    }

    /// The held inbox this guard writes to.
    pub fn held(&self) -> &Held {
        &self.0.held
    }

    /// Steps 2 to 6 for `fields` posted to `route` by `client`. `None`: not guarded.
    pub fn judge(
        &self,
        route: &str,
        fields: &[(String, String)],
        client: IpAddr,
    ) -> Option<Outcome> {
        let r = self.0.routes.get(route)?;
        let now = self.0.clock.now_ms();
        if r.policy.kind == crate::Kind::Auth {
            return Some(match r.rate(&self.0.salt, self.0.global_key, client, now) {
                Ok(()) => Outcome::Pass(Verdict::Ham),
                Err(ms) => Outcome::Limited(ms),
            });
        }
        let get = |name: &str| {
            fields
                .iter()
                .find(|(k, _)| k == name)
                .map_or_else(String::new, |(_, v)| v.clone())
        };
        if r.trapped(get) {
            return Some(Outcome::Fake);
        }
        if let Err(ms) = r.rate(&self.0.salt, self.0.global_key, client, now) {
            return Some(Outcome::Limited(ms));
        }
        // 6. score, over the visitor's own fields only.
        let named: Vec<(String, String)> = fields
            .iter()
            .filter(|(k, _)| !r.own_field(k))
            .cloned()
            .collect();
        let s = score(&named, &r.policy.score);
        Some(match s.verdict {
            Verdict::Spam | Verdict::Tarpit => Outcome::Hold(s),
            v => Outcome::Pass(v),
        })
    }
}

impl std::fmt::Debug for Anansi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Anansi")
            .field("routes", &self.0.routes.len())
            .finish_non_exhaustive()
    }
}
