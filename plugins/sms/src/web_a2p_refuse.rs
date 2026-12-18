//! Every [`A2pError`] as the A2P routes answer it.

use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;

use crate::web::{error, js};
use crate::A2pError;

pub(super) fn refuse(e: &A2pError) -> Response {
    let keeper = |why: &str| {
        js(
            StatusCode::CONFLICT,
            &json!({ "error": "keeper_only", "reason": why }),
        )
    };
    match e {
        A2pError::Rules(r) => js(
            StatusCode::UNPROCESSABLE_ENTITY,
            &json!({ "error": "sms.a2p_rules", "rules": r }),
        ),
        A2pError::NoCampaign | A2pError::Invalid(_) => {
            error(StatusCode::UNPROCESSABLE_ENTITY, "sms.invalid")
        }
        A2pError::NoPlan => error(StatusCode::NOT_FOUND, "sms.no_plan"),
        A2pError::Stale => error(StatusCode::CONFLICT, "sms.stale_plan"),
        A2pError::NotApproved => error(StatusCode::CONFLICT, "sms.not_approved"),
        A2pError::Order { why, .. } => js(
            StatusCode::CONFLICT,
            &json!({ "error": "sms.order", "reason": why }),
        ),
        A2pError::InFlight(_) => error(StatusCode::CONFLICT, "sms.in_flight"),
        A2pError::NotStuck => error(StatusCode::CONFLICT, "sms.not_stuck"),
        A2pError::NotWired => keeper("not_wired"),
        A2pError::KeeperOnly => keeper("live"),
        A2pError::AccountMismatch => error(StatusCode::CONFLICT, "sms.account"),
        A2pError::Budget(_) => error(StatusCode::PAYMENT_REQUIRED, "sms.budget"),
        A2pError::Provider(_) => error(StatusCode::BAD_GATEWAY, "sms.provider"),
        A2pError::Price(_) | A2pError::Store(_) => {
            error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed")
        }
    }
}
