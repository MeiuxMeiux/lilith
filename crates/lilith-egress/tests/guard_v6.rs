//! SEC-E3: IPv4-translated (::ffff:0:0:0/96) and the RFC 9637 documentation range
//! (3fff::/20) are refused as URL literals and as DNS answers (fake lookup, no network).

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
            .ok_or_else(|| io::Error::other("nx"));
        Box::pin(async move { r })
    }
}

const RANGES: [&str; 4] = [
    "::ffff:0:a00:1",
    "::ffff:0:808:808",
    "3fff::1",
    "3fff:fff::9",
];

fn ip(s: &str) -> IpAddr {
    s.parse().expect("ip")
}

fn egress() -> Egress {
    let mut t = HashMap::new();
    let mut hosts = Vec::new();
    for (i, s) in RANGES.iter().enumerate() {
        let name = format!("n{i}.nocturne.example");
        // a public answer alongside does not rescue the name
        t.insert(name.clone(), vec![ip("2606:4700::1111"), ip(s)]);
        hosts.push(name);
    }
    let hosts: Vec<&str> = hosts.iter().map(String::as_str).collect();
    let reg = Registry::new().with(Capability::new("test", &hosts));
    Egress::live_with(reg, Arc::new(ZeroCap), Arc::new(Table(t))).expect("client")
}

async fn refused(e: &Egress, url: &str) -> EgressError {
    e.send(Request::get("test", url)).await.expect_err(url)
}

#[tokio::test]
async fn new_ranges_refused_as_literals() {
    let e = egress();
    for s in RANGES {
        let err = refused(&e, &format!("https://[{s}]/")).await;
        assert!(
            matches!(err, EgressError::Blocked(got) if got == ip(s)),
            "{s}: {err}"
        );
    }
}

#[tokio::test]
async fn new_ranges_refused_as_resolved_answers() {
    let e = egress();
    for (i, s) in RANGES.iter().enumerate() {
        let err = refused(&e, &format!("https://n{i}.nocturne.example/")).await;
        assert!(
            matches!(err, EgressError::Blocked(got) if got == ip(s)),
            "{s}: {err}"
        );
    }
}
