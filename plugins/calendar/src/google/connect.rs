//! Connect: start (state + PKCE, single use, 10 minutes), finish (code exchange under
//! the vault-held client secret; the refresh token goes straight to the vault);
//! the screen state lives in `state.rs`.

use serde::Deserialize;

use super::pkce::{challenge, query, random};
use super::{Call, Keep, Val, Wire, ACCESS_NAME, AUTH_URL, CLIENT_SECRET_NAME, PENDING_MS};
use super::{REFRESH_NAME, SCOPES, TOKEN_URL};
use crate::error::{CalError, Result};
use crate::store::{sha_hex, Calendar};

/// Where to send the owner, and the state to expect back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub url: String,
    pub state: String,
}

#[derive(Deserialize)]
pub(crate) struct TokenAnswer {
    pub access_token: String,
    pub expires_in: i64,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub scope: String,
}

fn exchange_call(client_id: &str, redirect: &str, code: &str, verifier: &str) -> Call {
    let p = |s: &str| Val::Plain(s.to_string());
    let form = vec![
        ("grant_type", p("authorization_code")),
        ("code", p(code)),
        ("redirect_uri", p(redirect)),
        ("client_id", p(client_id)),
        ("client_secret", Val::Secret(CLIENT_SECRET_NAME)),
        ("code_verifier", p(verifier)),
    ];
    Call {
        method: "POST",
        url: TOKEN_URL.into(),
        bearer: None,
        form,
        json: None,
    }
}

impl Calendar {
    /// Begin a connect: the consent URL (offline access, exactly [`SCOPES`]).
    pub fn google_begin(&self, client_id: &str, redirect: &str, testing: bool) -> Result<Started> {
        if client_id.is_empty() || !redirect.starts_with("https://") {
            return Err(CalError::Invalid(
                "client id and an https redirect are needed".into(),
            ));
        }
        let (state, verifier) = (random()?, random()?);
        let sql = "INSERT INTO calendar_google_pending (state_hash, verifier, redirect, created_ms)
            VALUES (?1, ?2, ?3, ?4)";
        let args = (sha_hex(&state), verifier.as_str(), redirect, self.now());
        self.store.write(|t| t.execute(sql, args))?;
        self.g_set("client_id", client_id.to_string())?;
        self.g_set("testing", i64::from(testing))?;
        let ch = challenge(&verifier);
        let q = query(&[
            ("client_id", client_id),
            ("redirect_uri", redirect),
            ("response_type", "code"),
            ("scope", SCOPES),
            ("state", &state),
            ("code_challenge", &ch),
            ("code_challenge_method", "S256"),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ]);
        Ok(Started {
            url: format!("{AUTH_URL}?{q}"),
            state,
        })
    }

    /// The redirect came back: check the state (single use), exchange the code, keep the
    /// tokens in the vault. A refusal (`error`) or any failure is the Error state.
    pub fn google_finish(
        &self,
        state: &str,
        code: Option<&str>,
        error: Option<&str>,
        wire: &dyn Wire,
        keep: &dyn Keep,
    ) -> Result<()> {
        let sql = "SELECT verifier, redirect, created_ms FROM calendar_google_pending
            WHERE state_hash = ?1 AND used_ms IS NULL";
        let hash = sha_hex(state);
        let row = self
            .store
            .read(|t| t.opt::<(String, String, i64)>(sql, [&hash]))?;
        let Some((verifier, redirect, created)) = row else {
            return Err(CalError::Invalid("unknown or used state".into()));
        };
        let used = "UPDATE calendar_google_pending SET used_ms = ?2 WHERE state_hash = ?1";
        self.store.write(|t| t.execute(used, (&hash, self.now())))?;
        let fail = |e: &str| self.g_error(e).and(Err(CalError::Fetch(e.to_string())));
        if self.now() - created > PENDING_MS {
            return fail("the sign-in took too long; start again");
        }
        let code = match (code, error) {
            (Some(c), None) if !c.is_empty() => c,
            _ => return fail("Google did not grant access"),
        };
        let conf = self.g_conf()?;
        let call = exchange_call(&conf.client_id, &redirect, code, &verifier);
        let ans: TokenAnswer = match wire.send(&call) {
            Ok((200, body)) => serde_json::from_slice(&body)
                .map_err(|_| CalError::Fetch("token answer unreadable".into()))?,
            Ok((s, _)) => return fail(&format!("token exchange answered {s}")),
            Err(f) => return fail(&format!("token exchange: {f}")),
        };
        let granted = |s: &str| ans.scope.split(' ').any(|g| g == s);
        if !SCOPES.split(' ').all(granted) {
            return fail("both calendar permissions are needed");
        }
        let Some(refresh) = ans.refresh_token.as_deref() else {
            return fail("Google sent no refresh token; remove access and connect again");
        };
        keep.put(REFRESH_NAME, refresh).map_err(CalError::Seal)?;
        keep.put(ACCESS_NAME, &ans.access_token)
            .map_err(CalError::Seal)?;
        self.g_set("access_until_ms", self.now() + ans.expires_in * 1000)?;
        self.g_set("refresh_name", REFRESH_NAME.to_string())?;
        self.g_set("connected_ms", self.now())?;
        self.g_error("")
    }
}
