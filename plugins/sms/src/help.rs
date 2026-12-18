//! MSG-04: plain compliance help for the sender a product texts from. US carriers block
//! unregistered business texting: a 10-digit local number needs A2P 10DLC (brand +
//! campaign, covers SMS and MMS), a toll-free 8XX number needs toll-free verification,
//! a short code its own carrier approval. The client registers, in their own provider
//! account; lilith never registers, submits or pays for a client. Text only: no URLs,
//! no fees (they change), nothing here calls a provider.

use serde::Serialize;

/// The kind of sender, read from its form alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `+1` and a 10-digit local number: A2P 10DLC.
    Local,
    /// `+1` and an 8XX toll-free area code: toll-free verification.
    TollFree,
    /// 5 or 6 digits: a short code.
    ShortCode,
    /// A Messaging Service SID (`MG` + 32 hex): a pool of numbers.
    Service,
    /// Anything else: outside the US or not a sender we can read.
    Other,
}

/// US toll-free area codes.
pub const TOLL_FREE: [&str; 7] = ["800", "833", "844", "855", "866", "877", "888"];

/// Who registers, said once on every answer.
pub const WHO: &str =
    "The client registers, in their own provider account, under their own business \
name. We never register, submit or pay for a client; we only send once their number is approved.";

/// One kind's help: what applies and the steps the client takes.
#[derive(Debug, Serialize)]
pub struct Guide {
    pub id: &'static str,
    pub title: &'static str,
    pub applies: &'static str,
    pub steps: &'static [&'static str],
}

/// Every guide, in [`Kind`] order (the order the panel lists them).
pub static GUIDES: [Guide; 5] = [
    Guide { id: "local", title: "10-digit local number: A2P 10DLC",
        applies: "A normal 10-digit US number. Business texts (SMS and MMS) are blocked by US carriers until the number is on an approved A2P 10DLC campaign.",
        steps: &["Register the business as a brand (legal name, EIN, address, website).",
            "Register a campaign: what the texts are for, sample messages, how people opt in, and the STOP / HELP replies.",
            "Attach the number (or its Messaging Service) to the approved campaign.",
            "Wait for approval (days to a few weeks); the provider bills the brand and campaign fees to the client."] },
    Guide { id: "toll_free", title: "Toll-free 8XX number: toll-free verification",
        applies: "An 800, 833, 844, 855, 866, 877 or 888 number. Texts are blocked until the number passes toll-free verification; no 10DLC campaign is needed.",
        steps: &["Submit toll-free verification for the number: business details, use case, sample messages, opt-in proof and expected volume.",
            "Wait for approval (often a few business days); fix and resubmit if it is rejected."] },
    Guide { id: "short_code", title: "Short code",
        applies: "A 5 or 6 digit number. Each carrier approves it separately; this takes weeks and costs the most.",
        steps: &["Apply for the short code through the provider with the full program brief.", "Wait for every carrier to approve before sending."] },
    Guide { id: "service", title: "Messaging Service",
        applies: "A pool of sender numbers. Each number in it follows its own rule: local numbers need the service on an approved 10DLC campaign, toll-free numbers need verification.",
        steps: &["Check every number in the service against the rules above.", "Register the campaign on the service itself, not one number at a time."] },
    Guide { id: "other", title: "Other numbers",
        applies: "Not a US sender we can read. Rules differ by country: check the provider's guidance for that country before sending.",
        steps: &["Write the number in E.164 form (+ country code, digits only) to see its rule."] },
];

impl Kind {
    /// The guide for this kind.
    pub fn guide(self) -> &'static Guide {
        // GUIDES lists the kinds in declaration order.
        &GUIDES[self as usize]
    }
}

/// The kind of `sender` (spaces, dashes, dots and brackets ignored in numbers).
pub fn classify(sender: &str) -> Kind {
    let s = sender.trim();
    if s.len() == 34 && s.starts_with("MG") && s[2..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Kind::Service;
    }
    let plus = s.starts_with('+');
    let digits: String = s
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.' | '(' | ')' | '+'))
        .collect();
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Kind::Other;
    }
    if !plus && (5..=6).contains(&digits.len()) {
        return Kind::ShortCode;
    }
    match digits.strip_prefix('1') {
        Some(n) if plus && n.len() == 10 && !n.starts_with(['0', '1']) => {
            if TOLL_FREE.contains(&&n[..3]) {
                Kind::TollFree
            } else {
                Kind::Local
            }
        }
        _ => Kind::Other,
    }
}
