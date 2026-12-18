//! Name checks before anyone buys or points a domain (lesson: a registry put a restricted
//! TLD on hold and every site under it went dark). Warnings only; the owner decides.

/// TLDs whose registry verifies who you are or polices content; a hold takes all names down.
const RESTRICTED: &[(&str, &str)] = &[
    ("ngo", "verified non-profits only"),
    ("ong", "verified non-profits only"),
    ("bank", "verified banks only"),
    ("insurance", "licensed insurers only"),
    ("pharmacy", "verified pharmacies only"),
    ("gov", "government only"),
    ("edu", "accredited schools only"),
    ("mil", "military only"),
    ("int", "treaty organisations only"),
    ("law", "verified lawyers only"),
    ("abogado", "verified lawyers only"),
    ("cpa", "licensed accountants only"),
    ("realtor", "association members only"),
    ("xxx", "adult registry with its own rules"),
    ("adult", "adult registry with its own rules"),
    ("porn", "adult registry with its own rules"),
    ("sex", "adult registry with its own rules"),
];

/// Well-known marks; a name containing one invites a dispute or a takedown.
const MARKS: &[&str] = &[
    "google",
    "youtube",
    "apple",
    "iphone",
    "amazon",
    "microsoft",
    "xbox",
    "facebook",
    "instagram",
    "whatsapp",
    "tiktok",
    "paypal",
    "netflix",
    "disney",
    "nike",
    "visa",
    "mastercard",
    "tesla",
    "spotify",
    "discord",
    "twitch",
    "playstation",
    "nintendo",
    "openai",
];

pub fn warnings(domain: &str) -> Vec<String> {
    let mut out = Vec::new();
    let tld = domain.rsplit('.').next().unwrap_or("");
    if let Some((_, why)) = RESTRICTED.iter().find(|(t, _)| *t == tld) {
        out.push(format!(
            ".{tld} is a restricted TLD ({why}): its registry can put every name on hold"
        ));
    }
    let lower = domain.to_ascii_lowercase();
    for m in MARKS.iter().filter(|m| lower.contains(*m)) {
        out.push(format!("{domain:?} contains the trademark-like word {m:?}"));
    }
    if lower.contains("--") || lower.starts_with("xn--") {
        out.push("punycode or double hyphen: check how the name reads in a browser".into());
    }
    out
}

/// A plain lowercase DNS name: labels of a-z 0-9 -, at least two labels.
pub fn valid(domain: &str) -> bool {
    let labels: Vec<&str> = domain.split('.').collect();
    labels.len() >= 2
        && domain.len() <= 253
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restricted_tld_and_marks_warn() {
        assert!(warnings("nocturne.ong")[0].contains("restricted"));
        assert!(warnings("nocturne-paypal.com")
            .iter()
            .any(|w| w.contains("paypal")));
        assert!(warnings("nocturne.example").is_empty());
        assert!(valid("a.nocturne.example") && !valid("Nocturne.example") && !valid("nocturne"));
    }
}
