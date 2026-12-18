//! Step 5 and the trusted-proxy rule: forged X-Forwarded-For is ignored unless the peer
//! is a trusted proxy, and one guest cannot drain the shared pool.

use crate::common;
use common::*;
use lilith_anansi::{Outcome, PolicySet, Proxies, Verdict};

const POLICY: &str = r#"
trusted_proxies = ["127.0.0.1", "10.0.0.0/8"]

[routes."/contact"]
pad_ms = 0
rate.ip = { burst = 2, per_sec = 0.001 }
rate.subnet = { burst = 100, per_sec = 0.001 }
rate.global = { burst = 5, per_sec = 0.001 }
"#;

fn proxies() -> Proxies {
    Proxies::parse(&PolicySet::from_toml(POLICY).unwrap().trusted_proxies).unwrap()
}

#[test]
fn forwarded_header_counts_only_from_a_trusted_peer() {
    let p = proxies();
    let ip = |s: &str| s.parse().unwrap();
    let forged = Some("198.51.100.7");
    assert_eq!(p.client(ip("203.0.113.9"), forged), ip("203.0.113.9"));
    assert_eq!(p.client(ip("127.0.0.1"), forged), ip("198.51.100.7"));
    // Right to left, skipping our own proxies; a spoofed leftmost hop is not believed.
    let chain = Some("1.2.3.4, 198.51.100.7, 10.1.2.3");
    assert_eq!(p.client(ip("127.0.0.1"), chain), ip("198.51.100.7"));
    assert_eq!(p.client(ip("127.0.0.1"), Some("junk")), ip("127.0.0.1"));
    assert_eq!(p.client(ip("::ffff:127.0.0.1"), forged), ip("198.51.100.7"));
    assert!(Proxies::parse(&["10.0.0.0/40".into()]).is_err());
}

#[tokio::test]
async fn forged_forwarded_for_does_not_dodge_the_ip_cap() {
    let r = rig(POLICY);
    let app = app(&r);
    for (i, want) in [200, 200, 429].into_iter().enumerate() {
        let xff = format!("198.51.100.{i}");
        let got = send(&app, "203.0.113.9", Some(&xff), encode(&fill(&r, &[]))).await;
        assert_eq!(got.status, want, "hit {i}");
    }
    // Through the trusted proxy, distinct clients get their own buckets.
    for i in 0..2 {
        let xff = format!("192.0.2.{i}");
        let got = send(&app, "127.0.0.1", Some(&xff), encode(&fill(&r, &[]))).await;
        assert_eq!(got.status, 200, "proxied client {i}");
    }
}

#[test]
fn one_guest_cannot_drain_the_shared_pool() {
    let r = rig(POLICY);
    let pass = Outcome::Pass(Verdict::Ham);
    assert_eq!(judge(&r, "203.0.113.1", &[]), pass);
    assert_eq!(judge(&r, "203.0.113.1", &[]), pass);
    for _ in 0..50 {
        assert!(matches!(judge(&r, "203.0.113.1", &[]), Outcome::Limited(_)));
    }
    // The hammering guest spent only its own 2 tokens: 3 of 5 shared remain.
    assert_eq!(judge(&r, "203.0.113.2", &[]), pass);
    assert_eq!(judge(&r, "203.0.113.3", &[]), pass);
    assert_eq!(judge(&r, "203.0.113.4", &[]), pass);
    // The all-guests cap still holds for fresh guests.
    assert!(matches!(judge(&r, "203.0.113.5", &[]), Outcome::Limited(_)));
}

#[test]
fn ipv6_guest_rotating_inside_its_64_is_one_guest() {
    let r = rig(POLICY);
    assert!(matches!(judge(&r, "2001:db8::1", &[]), Outcome::Pass(_)));
    assert!(matches!(judge(&r, "2001:db8::2", &[]), Outcome::Pass(_)));
    assert!(matches!(judge(&r, "2001:db8::3", &[]), Outcome::Limited(_)));
}

#[tokio::test]
async fn proxy_appending_a_second_line_cannot_be_spoofed() {
    let r = rig(POLICY);
    let app = app(&r);
    // The guest forges line one; the trusted proxy appends the real peer on line two.
    for (i, want) in [200, 200, 429].into_iter().enumerate() {
        let xff = format!("198.51.100.{i}\n203.0.113.9");
        let got = send(&app, "127.0.0.1", Some(&xff), encode(&fill(&r, &[]))).await;
        assert_eq!(got.status, want, "hit {i}");
    }
}
