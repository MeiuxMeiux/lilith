//! Deliverability checklist: SPF, DKIM, Return-Path, DMARC as instructions for a human.
//! Pure function of the configured domain: no DNS lookup, no egress call, no change.
//! Every check's state is `unverified`; the human confirms it at their DNS host.

use serde_json::{json, Value};

use super::Reply;

/// The checklist for `domain`.
pub fn checklist(domain: &str) -> Reply {
    let d = domain.trim().trim_end_matches('.');
    let check =
        |id: &str, title: &str, kind: &str, host: String, value: String, how: &str| -> Value {
            json!({ "id": id, "title": title, "record_type": kind, "host": host,
                "value": value, "state": "unverified", "how": how })
        };
    let checks = vec![
        check(
            "spf",
            "SPF",
            "TXT",
            d.to_string(),
            "v=spf1 include:spf.mtasv.net ~all".into(),
            "Add the include to your one existing SPF TXT record (never publish two).",
        ),
        check(
            "dkim",
            "DKIM",
            "TXT",
            format!("<selector>._domainkey.{d}"),
            "copy the exact host and value from the sending provider's domain page".into(),
            "Create the TXT record exactly as shown by the provider, then press verify there.",
        ),
        check(
            "return_path",
            "Return-Path",
            "CNAME",
            format!("pm-bounces.{d}"),
            "pm.mtasv.net".into(),
            "Create the CNAME so bounces align with your domain.",
        ),
        check(
            "dmarc",
            "DMARC",
            "TXT",
            format!("_dmarc.{d}"),
            format!("v=DMARC1; p=none; rua=mailto:dmarc@{d}"),
            "Start with p=none, read the reports, then tighten to quarantine or reject.",
        ),
    ];
    Reply::ok(json!({
        "domain": d,
        "checks": checks,
        "note": "Instructions only. Lilith never resolves, checks or changes DNS; \
                 make these changes at your DNS host yourself.",
    }))
}
