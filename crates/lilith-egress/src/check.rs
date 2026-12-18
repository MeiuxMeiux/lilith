//! URL policy for one hop: https only, host on the capability list, no blocked IP literal.

use reqwest::Url;

use crate::error::EgressError;
use crate::guard::is_blocked;
use crate::policy::Capability;

/// Policy for one URL: https, a host on the capability list, and no blocked IP literal.
/// (Names are vetted again at resolve time; IP literals never reach the resolver.)
pub fn check(cap: &Capability, url: &Url) -> Result<(), EgressError> {
    if url.scheme() != "https" {
        return Err(EgressError::Scheme(url.scheme().to_string()));
    }
    let host = url
        .host()
        .ok_or_else(|| EgressError::BadUrl("no host".into()))?;
    match host {
        url::Host::Ipv4(ip) if is_blocked(ip.into()) => {
            return Err(EgressError::Blocked(ip.into()))
        }
        url::Host::Ipv6(ip) if is_blocked(ip.into()) => {
            return Err(EgressError::Blocked(ip.into()))
        }
        _ => {}
    }
    let name = url.host_str().unwrap_or_default();
    let port = url.port_or_known_default().unwrap_or(443);
    if !cap.allows(name, port, url.port().is_some()) {
        return Err(EgressError::OffList {
            capability: cap.name.clone(),
            host: name.to_string(),
        });
    }
    Ok(())
}
