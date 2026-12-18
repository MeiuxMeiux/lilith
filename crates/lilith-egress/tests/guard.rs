//! Address guard end to end, offline: IP literals are refused before any socket, and
//! a name whose DNS answer is private is refused inside the resolver (no connect).

use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::Arc;

use lilith_egress::{
    Capability, Egress, EgressError, Lookup, LookupFuture, Registry, Request, ZeroCap,
};

#[derive(Debug)]
struct Table(HashMap<String, Vec<IpAddr>>);

impl Lookup for Table {
    fn lookup(&self, host: &str) -> LookupFuture {
        let r = self
            .0
            .get(host)
            .cloned()
            .ok_or_else(|| io::Error::other("no such host"));
        Box::pin(async move { r })
    }
}

fn egress() -> Egress {
    let hosts = [
        "127.0.0.1",
        "10.0.0.1",
        "169.254.169.254",
        "[::1]",
        "[::ffff:127.0.0.1]",
        "db.nocturne.example",
        "meta.nocturne.example",
        "mixed.nocturne.example",
    ];
    let reg = Registry::new()
        .with(Capability::new("test", &hosts))
        .with(Capability::new("paid", &["api.nocturne.example"]).paid(5));
    let mut t = HashMap::new();
    let ip = |s: &str| s.parse::<IpAddr>().expect("ip");
    t.insert("db.nocturne.example".to_string(), vec![ip("10.0.0.5")]);
    t.insert("meta.nocturne.example".to_string(), vec![ip("fe80::1")]);
    t.insert(
        "mixed.nocturne.example".to_string(),
        vec![ip("93.184.216.34"), ip("192.168.0.9")],
    );
    Egress::live_with(reg, Arc::new(ZeroCap), Arc::new(Table(t))).expect("client")
}

async fn send(e: &Egress, cap: &str, url: &str) -> EgressError {
    e.send(Request::get(cap, url))
        .await
        .expect_err("must be refused")
}

#[tokio::test]
async fn ip_literals_refused_even_when_listed() {
    let e = egress();
    for (url, ip) in [
        ("https://127.0.0.1/", "127.0.0.1"),
        ("https://10.0.0.1/x", "10.0.0.1"),
        (
            "https://169.254.169.254/latest/meta-data/",
            "169.254.169.254",
        ),
        ("https://[::1]/", "::1"),
        ("https://[::ffff:127.0.0.1]/", "::ffff:127.0.0.1"),
    ] {
        let err = send(&e, "test", url).await;
        assert!(
            matches!(err, EgressError::Blocked(got) if got == ip.parse::<IpAddr>().expect("ip")),
            "{url}: {err}"
        );
    }
}

#[tokio::test]
async fn name_resolving_private_refused() {
    let e = egress();
    for (url, ip) in [
        ("https://db.nocturne.example/", "10.0.0.5"),
        ("https://meta.nocturne.example/", "fe80::1"),
        ("https://mixed.nocturne.example/", "192.168.0.9"),
    ] {
        let err = send(&e, "test", url).await;
        assert!(
            matches!(err, EgressError::Blocked(got) if got == ip.parse::<IpAddr>().expect("ip")),
            "{url}: {err}"
        );
    }
}

#[tokio::test]
async fn policy_refusals() {
    let e = egress();
    assert!(matches!(
        send(&e, "test", "https://elsewhere.example/").await,
        EgressError::OffList { .. }
    ));
    assert!(matches!(
        send(&e, "test", "http://db.nocturne.example/").await,
        EgressError::Scheme(_)
    ));
    assert!(matches!(
        send(&e, "nope", "https://db.nocturne.example/").await,
        EgressError::UnknownCapability(_)
    ));
    assert!(matches!(
        send(&e, "test", "https://db.nocturne.example:8443/").await,
        EgressError::OffList { .. }
    ));
    // decimal / short forms normalise to the loopback literal and are still caught
    assert!(matches!(
        send(&e, "test", "https://2130706433/").await,
        EgressError::Blocked(_)
    ));
    assert!(matches!(
        send(&e, "test", "https://127.1/").await,
        EgressError::Blocked(_)
    ));
}

#[tokio::test]
async fn paid_call_refused_at_zero_cap_before_send() {
    let err = send(&egress(), "paid", "https://api.nocturne.example/v1/art").await;
    assert!(matches!(err, EgressError::Ledger(_)), "{err}");
}
