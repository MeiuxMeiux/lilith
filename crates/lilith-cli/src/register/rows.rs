//! The DNS rows a new name needs, as zone-file lines. Subdomains reuse the parent's mail
//! (a From on a subdomain is refused by the mail check); roots get the full mail set.

use serde_json::{json, Value};

pub struct Ask<'a> {
    pub domain: &'a str,
    pub parent: Option<&'a str>,
    pub ip: &'a str,
    pub mail: &'a str,
}

fn row(name: &str, ty: &str, content: &str, why: &str) -> Value {
    json!({"name": format!("{name}."), "type": ty, "content": content, "why": why,
           "line": format!("{name}. 3600 IN {ty} {content}")})
}

pub fn rows(a: &Ask) -> Vec<Value> {
    let d = a.domain;
    let mut out = vec![row(d, "A", a.ip, "web: points at the box")];
    if a.parent.is_some() {
        return out;
    }
    out.push(row(
        &format!("www.{d}"),
        "CNAME",
        &format!("{d}."),
        "web: www follows the root",
    ));
    if a.mail == "none" {
        return out;
    }
    out.push(row(
        d,
        "TXT",
        "\"v=spf1 include:spf.mtasv.net ~all\"",
        "mail: SPF for the sender",
    ));
    out.push(row(
        &format!("<selector>pm._domainkey.{d}"),
        "TXT",
        "\"<dkim value from the mail provider>\"",
        "mail: DKIM (host and value come from the provider's domain setup)",
    ));
    out.push(row(
        &format!("pm-bounces.{d}"),
        "CNAME",
        "pm.mtasv.net.",
        "mail: return path",
    ));
    out.push(row(
        &format!("_dmarc.{d}"),
        "TXT",
        &format!("\"v=DMARC1; p=none; rua=mailto:dmarc@{d}\""),
        "mail: DMARC, move to quarantine after a clean week",
    ));
    if a.mail == "receive" {
        out.push(row(d, "MX", "10 inbound.postmarkapp.com.", "mail: inbound"));
    }
    out
}

/// Where mail is sent From for this name.
pub fn from(a: &Ask) -> String {
    match (a.parent, a.mail) {
        (_, "none") => "no mail".into(),
        (Some(p), _) => {
            format!("noreply@{p} (the parent's verified domain; never a subdomain From)")
        }
        (None, _) => format!("noreply@{}", a.domain),
    }
}
