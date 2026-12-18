//! One repoint: check the URL, refuse show-only coins, send through the host's egress
//! port (scoped to this plugin: secret refs swapped, hosts allowlisted, recorded
//! fixtures in tests), then store the confirmed destination with an old/new audit event.
//! A failed or unconfirmed call stores nothing.

use lilith_sdk::caps::EgressPort;
use serde::Serialize;

use crate::{dest, provider, Coins, Error, Result};

/// What changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Repointed {
    pub slug: String,
    pub old: String,
    pub destination: String,
}

/// Point coin `slug` at `to` for `actor` (the caller has checked permission + step-up).
pub async fn repoint(
    svc: &Coins,
    egress: &dyn EgressPort,
    actor: &str,
    slug: &str,
    to: &str,
) -> Result<Repointed> {
    let to = dest::check(to)?.to_string();
    let coin = svc.get(slug)?;
    let req = provider::request(&coin, &to)?;
    if !req.url.starts_with(coin.provider.trim_end_matches('/')) {
        return Err(Error::Bad("provider url"));
    }
    let res = egress.send(req).await.map_err(Error::Egress)?;
    let got = provider::confirmed(&res, &to)?;
    svc.record(actor, slug, &coin.destination, &got)?;
    Ok(Repointed {
        slug: coin.slug,
        old: coin.destination,
        destination: got,
    })
}
