//! The one path to the network for paid calls: `Ctx::http` (grant + host check, then the
//! host's egress: secret-ref swap, ledger, replay/live), then one append-only
//! `genart_calls` row holding sha256 + byte size of prompt and output, never the text.

use lilith_sdk::caps::{Ctx, HttpRequest, HttpResponse};
use sha2::{Digest, Sha256};

use super::price::Estimate;
use super::GenError;

/// What is being asked, for the price check and the log row.
#[derive(Debug, Clone)]
pub struct Call<'r> {
    pub provider: String,
    /// `text` or `image`.
    pub kind: &'static str,
    pub model: &'r str,
    pub prompt: &'r str,
    pub at_ms: i64,
    /// Zero until priced; every request that leaves carries its estimate.
    pub estimate: Estimate,
}

/// Lowercase hex sha256.
pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Send `req` for `call` and log the outcome. Non-2xx answers become
/// [`GenError::Status`]; refusals by grants, egress or ledger stay [`GenError::Cap`].
pub async fn send<H>(
    ctx: &Ctx<'_, H>,
    call: &Call<'_>,
    req: HttpRequest,
) -> Result<HttpResponse, GenError> {
    match ctx.http(req).await {
        Ok(r) if (200..300).contains(&r.status) => {
            log(ctx, call, Some(&r), "ok")?;
            Ok(r)
        }
        Ok(r) => {
            log(ctx, call, Some(&r), "status")?;
            Err(GenError::Status {
                provider: call.provider.clone(),
                status: r.status,
            })
        }
        Err(e) => {
            let outcome = if e.denied().is_some() {
                "refused:grant"
            } else {
                "failed"
            };
            log(ctx, call, None, outcome)?;
            Err(e.into())
        }
    }
}

/// Append one `genart_calls` row: hashes and sizes only.
pub fn log<H>(
    ctx: &Ctx<'_, H>,
    call: &Call<'_>,
    resp: Option<&HttpResponse>,
    outcome: &str,
) -> Result<(), GenError> {
    let prompt = call.prompt.as_bytes();
    let (p_sha, p_len) = (sha256_hex(prompt), prompt.len() as i64);
    let out_sha = resp.map(|r| sha256_hex(&r.body));
    let out_len = resp.map(|r| r.body.len() as i64);
    let status = resp.map(|r| i64::from(r.status));
    let est = i64::try_from(call.estimate.micro_usd).unwrap_or(i64::MAX);
    ctx.execute(
        "INSERT INTO genart_calls (at_ms, provider, kind, model, estimate_micro_usd, \
         prompt_sha256, prompt_len, output_sha256, output_len, status, outcome) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        &[
            &call.at_ms,
            &call.provider,
            &call.kind,
            &call.model,
            &est,
            &p_sha,
            &p_len,
            &out_sha,
            &out_len,
            &status,
            &outcome,
        ],
    )?;
    Ok(())
}
