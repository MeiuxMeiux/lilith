//! Google calendar host ports (DS-43). [`GoogleWire`] turns a plugin [`Call`] into one
//! lilith-egress request under `calendar:google` ([`google_cap`]): the bearer and every
//! [`Val::Secret`] form value are vault NAMES, swapped in here only if the calendar
//! manifest grants them (the vault re-checks the same grant); an ungranted name, or a
//! plain value that smuggles a ref marker, is refused and audited, nothing sent.
//! [`VaultKeep`] stores tokens by granted name, write only. Tests replay fixtures.

use std::collections::BTreeSet;

use lilith_egress::{Capability, EgressError, Method, Request, SecretForm, SECRET_REF};
use lilith_kernel::plugins::ports::Host;
use lilith_plugin_calendar::google::{Call, Keep, Val, Wire, CAP_GOOGLE, GOOGLE_HOSTS};
use lilith_plugin_calendar::FetchFail;
use lilith_sdk::caps::{AuditSink, DENIED_ACTION};

use super::{block_on, Wiring, ID};

/// The `calendar:google` egress capability (free; only the google token and API hosts).
pub fn google_cap() -> Capability {
    Capability::new(CAP_GOOGLE, GOOGLE_HOSTS)
}

/// The calendar plugin's granted secret names (manifest `secrets = [..]`).
fn grant(w: &Wiring) -> Result<(BTreeSet<String>, &Host), String> {
    let (plugins, host) = w.get()?;
    let m = plugins.manifest(ID).ok_or("calendar plugin not loaded")?;
    Ok((m.secrets.iter().cloned().collect(), host))
}

/// Sends google calls through the host egress with vault values swapped in at the wire.
#[derive(Debug, Clone)]
pub struct GoogleWire(pub Wiring);

impl GoogleWire {
    /// The egress request for `call` (secrets in place), or the audited refusal.
    pub fn request(call: &Call, host: &Host, grant: &BTreeSet<String>) -> Result<Request, String> {
        let deny = |name: &str, why: &str| {
            let data = format!("{{\"kind\":\"secret-ref\",\"reason\":\"{why}\"}}");
            let target = format!("secret-ref:{name}");
            let _ = host
                .audit
                .append("plugin:calendar", DENIED_ACTION, &target, &data);
            format!("denied {target}: {why}")
        };
        let vault = &host.secrets.0;
        let take = |name: &str, bearer: bool| {
            let got = match bearer {
                true => vault.bearer_for(name, grant),
                false => vault.header_for(name, grant),
            };
            got.map_err(|_| deny(name, "not granted or unset"))
        };
        let method = Method::from_bytes(call.method.as_bytes()).map_err(|e| e.to_string())?;
        let mut r = Request::get(CAP_GOOGLE, &call.url);
        if let Some(n) = call.bearer {
            r = r.secret_bearer("authorization", n, take(n, true)?.expose());
        }
        if let Some(j) = &call.json {
            return Ok(r
                .header("content-type", "application/json")
                .body(method, j.clone().into_bytes()));
        }
        if call.form.is_empty() {
            r.method = method;
            return Ok(r);
        }
        let mut f = SecretForm::new();
        for (k, v) in &call.form {
            f = match v {
                Val::Plain(p) if p.contains(SECRET_REF) => {
                    return Err(deny(&format!("<in form {k}>"), "ref inside a plain value"))
                }
                Val::Plain(p) => f.plain(k, p),
                Val::Secret(n) => f.secret(k, n, take(n, false)?.expose()),
            };
        }
        Ok(r.secret_form(method, f))
    }
}

impl Wire for GoogleWire {
    fn send(&self, call: &Call) -> Result<(u16, Vec<u8>), FetchFail> {
        let (grant, host) = grant(&self.0).map_err(|_| FetchFail::Network)?;
        let req = Self::request(call, host, &grant).map_err(|_| FetchFail::Blocked)?;
        match block_on(host.egress.0.send(req)).map_err(|_| FetchFail::Network)? {
            Ok(r) => Ok((r.status, r.body)),
            Err(EgressError::Timeout) => Err(FetchFail::Timeout),
            Err(EgressError::TooLarge(_)) => Err(FetchFail::TooLarge),
            Err(_) => Err(FetchFail::Blocked),
        }
    }
}

/// Write-only vault port: a token lands under a name the calendar manifest grants.
#[derive(Debug, Clone)]
pub struct VaultKeep(pub Wiring);

impl Keep for VaultKeep {
    fn put(&self, name: &str, value: &str) -> Result<(), String> {
        let (grant, host) = grant(&self.0)?;
        if !grant.contains(name) {
            return Err(format!("secret {name} is not granted to calendar"));
        }
        let put = host.secrets.0.put(name, value.as_bytes());
        put.map(|_| ()).map_err(|e| e.to_string())
    }
}
