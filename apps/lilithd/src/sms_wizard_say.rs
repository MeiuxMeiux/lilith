//! W5-09b result codes: a library refusal as (status, code), and each code as the one
//! sentence the page shows (a fixed set; unknown codes show nothing); the notices ($0 cap,
//! provider, step-up), the step list and each step's cost line.

use axum::http::StatusCode;
use lilith_ledger::prices::Prices;
use lilith_plugin_sms::{A2pError, A2pEvent, A2pStep};

use super::page::View;
use crate::ui::esc;

/// A result code from the query or a refusal, as the sentence shown (unknown = none).
pub fn flash(code: &str) -> Option<&'static str> {
    Some(match code {
        "approved" => "Plan approved. Submit it while it is still current.",
        "executed" => "Submitted to the fake provider. The resource is listed on the plan.",
        "csrf" => "This form expired. Reload the page and try again.",
        "step_up" => "Approve and submit need a passkey step-up in the last 5 minutes. Step up in the admin, then try again.",
        "not_wired" => "No provider is wired: submitting is keeper only.",
        "live" => "Live submissions are keeper only.",
        "budget" => "Refused before any call: the sms:a2p cap is $0.",
        "stale" => "Settings or prices changed since this plan: make a new plan.",
        "not_approved" => "Approve the plan before submitting it.",
        "brand_first" => "Submit the brand before the campaign.",
        "already" => "This step was already submitted.",
        "no_plan" => "No such plan.",
        "account" => "The provider account does not match the pinned account.",
        "provider" => "The provider refused the submission.",
        "failed" => "Something went wrong; nothing was submitted.",
        _ => return None,
    })
}

/// Status and result code for a library refusal.
pub fn refusal(e: &A2pError) -> (StatusCode, &'static str) {
    use StatusCode as S;
    match e {
        A2pError::NoPlan => (S::NOT_FOUND, "no_plan"),
        A2pError::Stale => (S::CONFLICT, "stale"),
        A2pError::NotApproved => (S::CONFLICT, "not_approved"),
        A2pError::Order {
            why: "brand first", ..
        } => (S::CONFLICT, "brand_first"),
        A2pError::Order { .. } => (S::CONFLICT, "already"),
        A2pError::NotWired => (S::CONFLICT, "not_wired"),
        A2pError::KeeperOnly => (S::CONFLICT, "live"),
        A2pError::AccountMismatch => (S::CONFLICT, "account"),
        A2pError::Budget(_) => (S::PAYMENT_REQUIRED, "budget"),
        A2pError::Provider(_) => (S::BAD_GATEWAY, "provider"),
        _ => (S::INTERNAL_SERVER_ERROR, "failed"),
    }
}

fn dollars(micros: u64) -> String {
    format!(
        "${}.{:02}",
        micros / 1_000_000,
        (micros % 1_000_000) / 10_000
    )
}

pub(super) fn cost(step: A2pStep) -> String {
    let p = Prices::builtin();
    let u = |k: &str| p.unit(k).map(dollars).unwrap_or_else(|_| "unpriced".into());
    match step {
        A2pStep::Brand => format!("{} once", u("sms.brand_once")),
        A2pStep::Campaign => format!(
            "{} once + {} a month",
            u("sms.campaign_once"),
            u("sms.campaign_month")
        ),
    }
}

pub(super) fn notices(v: &View) -> String {
    let cap = v.cap.map_or("$0 (unreadable)".into(), dollars);
    let live = match v.provider {
        Some("fake") => "Provider: fake (test submissions only, nothing leaves this server).".to_string(),
        Some(_) => format!("Live provider: submissions hold on the sms:a2p cap ({cap} a month) and stay keeper only."),
        None => format!("Live submission is off: no provider is wired and the sms:a2p cap is {cap}. Plans stay dry runs."),
    };
    let mut s = format!(
        "<p class=\"a2-note a2-cap\" role=\"status\">{}</p>",
        esc(&live)
    );
    if !v.stepped_up {
        s += "<p class=\"a2-note\">Approve and submit need a passkey step-up (5 minutes). \
              <a href=\"/admin\">Step up in the admin</a>, then reload.</p>";
    }
    if let Some(f) = v.flash {
        s += &format!("<p class=\"a2-flash\" role=\"alert\">{}</p>", esc(f));
    }
    s
}

fn state_of(v: &View, step: A2pStep) -> &'static str {
    let mut best = None;
    for p in v.plans.iter().filter(|p| p.step == step) {
        best = best.max(Some(p.state));
    }
    match best {
        None => "not planned",
        Some(A2pEvent::Created) => "planned",
        Some(A2pEvent::Approved) => "approved",
        Some(A2pEvent::Executed) => "submitted",
    }
}

pub(super) fn steps(v: &View) -> String {
    let li: String = A2pStep::ALL
        .iter()
        .map(|s| {
            format!(
                "<li><strong>{}</strong> <span class=\"a2-state\">{}</span></li>",
                s.as_str(),
                state_of(v, *s)
            )
        })
        .collect();
    format!("<ol class=\"a2-steps\" aria-label=\"Steps\">{li}</ol>")
}
