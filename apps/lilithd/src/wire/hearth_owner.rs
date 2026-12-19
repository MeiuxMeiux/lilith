//! HEARTH-03a: wizard step 3 ("Make your owner key"). The Hearth window holds this boot's
//! wizard token, not the setup link the terminal printed; this hands the page that link's
//! one-time token (behind the same gate) so it runs the existing setup ceremony
//! (`/admin/api/setup/begin` + `finish`) in-page. No new way to make an owner: the token is
//! the same single-use, 30-minute link token, and the gate closes once the owner exists.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// The token part of a `<origin>/admin/setup#<token>` link (`None` = no link this boot).
pub fn token_of(link: Option<&str>) -> Option<String> {
    let (_, t) = link?.split_once("/admin/setup#")?;
    (!t.is_empty()).then(|| t.to_string())
}

/// `POST /hearth/api/owner` -> `{token}`. No link this boot (an owner existed at boot, so
/// the gate is closed anyway) = 404, the gate's own answer.
pub fn reply(token: Option<&str>) -> Response {
    match token {
        Some(t) => Json(json!({ "token": t })).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::token_of;

    #[test]
    fn token_comes_from_the_fragment_only() {
        let l = "http://localhost:8787/admin/setup#abc123";
        assert_eq!(token_of(Some(l)).as_deref(), Some("abc123"));
        assert_eq!(token_of(Some("http://localhost:8787/admin/setup#")), None);
        assert_eq!(token_of(Some("http://localhost:8787/admin/other#x")), None);
        assert_eq!(token_of(None), None);
    }
}
