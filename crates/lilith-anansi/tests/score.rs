//! Step 6: thresholds hold at their edges, and the blocklist never says which field (or
//! which term) matched.

use crate::common;
use common::*;
use lilith_anansi::{score, Outcome, PolicySet, ScorePolicy, Verdict};
use lilith_kernel::limits::solve;

fn rules() -> ScorePolicy {
    ScorePolicy {
        suspect: 3,
        spam: 6,
        link_weight: 1,
        phrase_weight: 2,
        phrases: vec!["Free Money".into()],
        blocked: vec!["nocturne-spam.test".into(), "bulk-offer".into()],
    }
}

fn f(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn thresholds_hold_at_the_edges() {
    let r = rules();
    let links = |n: usize| "https://nocturne.test ".repeat(n);
    let cases = [
        (0, Verdict::Ham),
        (2, Verdict::Ham),
        (3, Verdict::Suspect),
        (5, Verdict::Suspect),
        (6, Verdict::Spam),
        (9, Verdict::Spam),
    ];
    for (n, want) in cases {
        let s = score(&f(&[("msg", &links(n))]), &r);
        assert_eq!(
            (s.points, s.verdict),
            (u32::try_from(n).unwrap(), want),
            "{n} links"
        );
    }
    let s = score(
        &f(&[("msg", "get FREE money"), ("site", "www.nocturne.test")]),
        &r,
    );
    assert_eq!((s.points, s.verdict), (3, Verdict::Suspect));
    assert!(!s.blocked);
}

#[test]
fn field_names_are_not_scored() {
    let s = score(&f(&[("free money https://x", "hello")]), &rules());
    assert_eq!((s.points, s.verdict), (0, Verdict::Ham));
}

#[test]
fn blocklist_never_says_which_field_matched() {
    let r = rules();
    let a = score(&f(&[("email", "x@nocturne-spam.test"), ("msg", "hi")]), &r);
    let b = score(
        &f(&[("email", "x@nocturne.test"), ("msg", "a bulk-offer")]),
        &r,
    );
    assert_eq!(a, b, "same answer whichever field or term matched");
    assert!(a.blocked && a.verdict == Verdict::Spam);
    let dbg = format!("{a:?}");
    for leak in ["email", "msg", "nocturne-spam", "bulk-offer"] {
        assert!(!dbg.contains(leak), "{dbg} names {leak}");
    }
}

#[tokio::test]
async fn held_blocklist_row_names_no_field_or_term() {
    let r = rig("[routes.\"/contact\"]\npad_ms = 0\nscore.blocked = [\"bulk-offer\"]\n");
    let body = encode(&fill(&r, &[("company", "Bulk-Offer ltd")]));
    let got = send(&app(&r), "203.0.113.5", None, body).await;
    assert_eq!((got.verdict, got.body.as_str()), (None, OK));
    let row = &r.held.open(1).unwrap()[0];
    assert_eq!(
        (row.reason.as_str(), row.verdict.as_str()),
        ("blocklist", "spam")
    );
}

#[test]
fn proof_of_work_when_on() {
    let r = rig("[routes.\"/contact\"]\npow_bits = 8\n");
    let t = r.anansi.issue("/contact").unwrap();
    let pc = t.pow.unwrap();
    r.clock.advance(3_000);
    let base = vec![("_t".to_string(), t.time), ("_n".to_string(), t.nonce)];
    let mut bad = base.clone();
    bad.extend([
        ("_pc".to_string(), pc.clone()),
        ("_ps".to_string(), "x".to_string()),
    ]);
    assert_eq!(
        r.anansi
            .judge("/contact", &bad, "203.0.113.5".parse().unwrap()),
        Some(Outcome::Fake)
    );
    let t = r.anansi.issue("/contact").unwrap();
    let pc = t.pow.unwrap();
    r.clock.advance(3_000);
    let sol = solve(&pc).unwrap();
    let good = vec![
        ("_t".into(), t.time),
        ("_n".into(), t.nonce),
        ("_pc".into(), pc),
        ("_ps".into(), sol),
    ];
    let out = r
        .anansi
        .judge("/contact", &good, "203.0.113.5".parse().unwrap());
    assert_eq!(out, Some(Outcome::Pass(Verdict::Ham)));
}

#[test]
fn policy_toml_parses_and_refuses_unknown_keys() {
    let set = PolicySet::from_toml(
        "[routes.\"/contact\"]\npow_bits = 12\nrate.ip = { burst = 3, per_sec = 0.5 }\n",
    )
    .unwrap();
    let p = &set.routes["/contact"];
    assert_eq!(
        (p.pow_bits, p.rate.ip.burst, p.honeypot.as_str()),
        (12, 3, "website")
    );
    assert!(PolicySet::from_toml("[routes.\"/x\"]\nhoneypots = \"a\"\n").is_err());
}
