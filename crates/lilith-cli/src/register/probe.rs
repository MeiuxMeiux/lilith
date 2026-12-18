//! `lilith ravens probe <host>` (M34 Ravens): after DNS and deploy, is the name really up
//! and safe? DNS answer (with --ip), https status, and the .env/.git dotfile probes, every
//! fetch through lilith-egress (doctor web's fetcher; replay fixtures in tests).

use crate::doctor::web::{fetch::Fetcher, headers};
use crate::doctor::Check;
use std::net::ToSocketAddrs;
use url::Url;

pub fn dns(host: &str, ip: &str) -> Check {
    if std::env::var_os(crate::doctor::web::fetch::REPLAY_ENV).is_some() {
        return Check::warn(
            "dns",
            "replay mode: DNS not looked up",
            "run without replay",
        );
    }
    match (host, 443).to_socket_addrs() {
        Ok(a) => {
            let got: Vec<String> = a.map(|s| s.ip().to_string()).collect();
            if got.iter().any(|g| g == ip) {
                Check::pass("dns", format!("{host} -> {}", got.join(", ")))
            } else {
                Check::fail(
                    "dns",
                    format!("{host} -> {} (want {ip})", got.join(", ")),
                    "fix the A row, then wait for the TTL",
                )
            }
        }
        Err(e) => Check::fail(
            "dns",
            format!("{host} does not resolve: {e}"),
            "add the A row from lilith register",
        ),
    }
}

pub fn run(host: &str, ip: Option<&str>) -> Vec<Check> {
    let mut out: Vec<Check> = ip.map(|i| dns(host, i)).into_iter().collect();
    let Ok(base) = Url::parse(&format!("https://{host}/")) else {
        out.push(Check::fail(
            "https",
            format!("{host:?} is not a host"),
            "pass a plain name",
        ));
        return out;
    };
    let f = match Fetcher::from_env() {
        Ok(f) => f,
        Err(e) => {
            out.push(Check::fail("https", format!("no runtime: {e}"), "retry"));
            return out;
        }
    };
    out.push(match f.get(&base) {
        Ok(r) if r.status < 400 => Check::pass("https", format!("GET / -> {}", r.status)),
        Ok(r) => Check::fail(
            "https",
            format!("GET / -> {}", r.status),
            "check the vhost and the service",
        ),
        Err(e) => Check::fail(
            "https",
            format!("GET / failed: {e}"),
            "check DNS, the certificate and the vhost",
        ),
    });
    out.extend(headers::dotfiles(&f, &base));
    out
}
