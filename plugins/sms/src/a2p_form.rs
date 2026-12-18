//! A2P 10DLC wizard input (W5-09): the brand and campaign the owner fills in, one step
//! at a time. Strict JSON (unknown keys refused). Nothing here is a secret: the tax id
//! and contact identity are entered by the keeper at the provider, never here.

use serde::{Deserialize, Serialize};

/// Step 1: who sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brand {
    pub legal_name: String,
    /// The name every message, consent line and reply carries.
    pub display_name: String,
    /// `https://` site where the consent form lives.
    pub website: String,
    /// One of [`VERTICALS`].
    pub vertical: String,
    /// ISO country; 10DLC is `US` only.
    pub country: String,
}

/// Step 2: what is sent, and how members opt in and out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    /// One of [`USE_CASES`].
    pub use_case: String,
    pub description: String,
    /// 2..=5 sample messages, each naming the brand.
    pub samples: Vec<String>,
    /// The consent copy shown beside the number field (call to action).
    pub consent: String,
    /// The reply to STOP.
    pub opt_out_reply: String,
    /// The reply to HELP.
    pub help_reply: String,
}

/// Brand verticals the wizard offers.
pub const VERTICALS: &[&str] = &[
    "technology",
    "retail",
    "education",
    "healthcare",
    "professional",
    "nonprofit",
    "entertainment",
    "other",
];

/// Campaign use cases the wizard offers.
pub const USE_CASES: &[&str] = &[
    "account_notification",
    "customer_care",
    "delivery_notification",
    "two_factor",
    "marketing",
    "mixed",
];

/// Opt-out keywords declared on the campaign (the inbound handler honours these).
pub const OPT_OUT_KEYWORDS: &[&str] = &["STOP", "UNSUBSCRIBE", "CANCEL", "END", "QUIT"];
/// Help keywords declared on the campaign.
pub const HELP_KEYWORDS: &[&str] = &["HELP", "INFO"];
