//! A2P content rules (W5-09): every check returns a stable code, so the wizard shows
//! each problem and tests pin each rule. An empty list = the step may be planned.

use crate::a2p_form::{Brand, Campaign, USE_CASES, VERTICALS};

const SHORTENERS: &[&str] = &[
    "bit.ly",
    "tinyurl.com",
    "t.co",
    "goo.gl",
    "ow.ly",
    "is.gd",
    "buff.ly",
    "rb.gy",
];

fn n(s: &str) -> usize {
    s.trim().chars().count()
}
fn has(hay: &str, needle: &str) -> bool {
    !needle.trim().is_empty() && hay.to_lowercase().contains(&needle.trim().to_lowercase())
}
/// A whole word, any case ("Reply STOP to end" has `stop`; "nonstop" does not).
fn word(hay: &str, w: &str) -> bool {
    hay.split(|c: char| !c.is_alphanumeric())
        .any(|t| t.eq_ignore_ascii_case(w))
}
fn shortened(s: &str) -> bool {
    s.split_whitespace().any(|tok| {
        let t = tok.to_lowercase();
        let t = t
            .trim_start_matches("https://")
            .trim_start_matches("http://");
        let host = t.split('/').next().unwrap_or("");
        SHORTENERS.contains(&host.trim_start_matches("www."))
    })
}
fn control(s: &str) -> bool {
    s.chars().any(|c| c.is_control() && c != '\n')
}

/// Brand rules.
pub fn brand(b: &Brand) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut rule = |bad: bool, code: &'static str| {
        if bad {
            out.push(code);
        }
    };
    let texts = [
        &b.legal_name,
        &b.display_name,
        &b.website,
        &b.vertical,
        &b.country,
    ];
    rule(texts.iter().any(|t| control(t)), "text.control");
    rule(!(2..=100).contains(&n(&b.legal_name)), "brand.legal_name");
    rule(
        !(2..=40).contains(&n(&b.display_name)),
        "brand.display_name",
    );
    let site = b.website.strip_prefix("https://").unwrap_or("");
    let host = site.split('/').next().unwrap_or("");
    let site_ok =
        b.website.len() <= 200 && host.contains('.') && !b.website.contains(char::is_whitespace);
    rule(!site_ok, "brand.website");
    rule(!VERTICALS.contains(&b.vertical.as_str()), "brand.vertical");
    rule(b.country != "US", "brand.country");
    out
}

/// Campaign rules (the brand's display name must appear in samples, consent, replies).
pub fn campaign(b: &Brand, c: &Campaign) -> Vec<&'static str> {
    let name = b.display_name.as_str();
    let mut out = Vec::new();
    let mut rule = |bad: bool, code: &'static str| {
        if bad {
            out.push(code);
        }
    };
    let texts = [
        &c.use_case,
        &c.description,
        &c.consent,
        &c.opt_out_reply,
        &c.help_reply,
    ];
    let ctl = texts.iter().any(|t| control(t)) || c.samples.iter().any(|s| control(s));
    rule(ctl, "text.control");
    rule(
        !USE_CASES.contains(&c.use_case.as_str()),
        "campaign.use_case",
    );
    rule(
        !(40..=1024).contains(&n(&c.description)),
        "campaign.description",
    );
    let s = &c.samples;
    rule(!(2..=5).contains(&s.len()), "samples.count");
    rule(
        s.iter().any(|m| !(20..=320).contains(&n(m))),
        "samples.length",
    );
    rule(s.iter().any(|m| !has(m, name)), "samples.brand");
    rule(s.iter().any(|m| shortened(m)), "samples.shortener");
    let distinct = s.iter().enumerate().all(|(i, m)| {
        s[..i]
            .iter()
            .all(|o| o.trim().to_lowercase() != m.trim().to_lowercase())
    });
    rule(!distinct, "samples.distinct");
    let promo = matches!(c.use_case.as_str(), "marketing" | "mixed");
    rule(promo && !s.iter().any(|m| word(m, "stop")), "samples.stop");
    let k = &c.consent;
    rule(!(40..=1024).contains(&n(k)), "consent.length");
    rule(!has(k, name), "consent.brand");
    let rates = has(k, "msg & data rates may apply") || has(k, "message and data rates may apply");
    rule(!rates, "consent.rates");
    rule(!has(k, "frequency"), "consent.frequency");
    rule(!word(k, "stop"), "consent.stop");
    rule(!word(k, "help"), "consent.help");
    let o = &c.opt_out_reply;
    rule(!(10..=160).contains(&n(o)), "opt_out.length");
    rule(!has(o, name), "opt_out.brand");
    rule(
        !(has(o, "unsubscribed") || has(o, "opted out")),
        "opt_out.confirm",
    );
    let h = &c.help_reply;
    rule(!(10..=160).contains(&n(h)), "help.length");
    rule(!has(h, name), "help.brand");
    let digits = h.chars().filter(char::is_ascii_digit).count();
    rule(
        !(h.contains('@') || h.contains("https://") || digits >= 10),
        "help.contact",
    );
    rule(!word(h, "stop"), "help.stop");
    out
}
