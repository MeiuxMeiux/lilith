//! Map S3 error responses to typed storage errors with a human-readable fix.
//! The XML body is read only for its `<Code>`; nothing else from it is surfaced.

use lilith_egress::{EgressError, Response};

use crate::StorageError;

/// The `<Code>` of an S3 XML error body, if any (ASCII alphanumerics only).
pub fn error_code(body: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(body).ok()?;
    let start = s.find("<Code>")? + "<Code>".len();
    let len = s[start..].find("</Code>")?;
    let code = &s[start..start + len];
    let ok =
        !code.is_empty() && code.len() <= 64 && code.bytes().all(|b| b.is_ascii_alphanumeric());
    ok.then(|| code.to_string())
}

/// What a human should do about a credential-class error code.
pub fn credential_fix(code: &str) -> Option<&'static str> {
    Some(match code {
        "SignatureDoesNotMatch" => {
            "the secret access key does not match the access key id; re-enter the \
             bucket's secret in the admin GUI (Keys), and check the server clock is in sync"
        }
        "InvalidAccessKeyId" => {
            "the access key id is unknown to the provider (typo, deleted or wrong account); \
             create a bucket-scoped token and re-enter both values in the admin GUI (Keys)"
        }
        "AccessDenied" => {
            "the token is valid but not allowed on this bucket; scope the token to this \
             bucket with object read/write in the provider dashboard"
        }
        "RequestTimeTooSkewed" => "the server clock is off by more than 15 minutes; sync NTP",
        "ExpiredToken" => "the token has expired; mint a new bucket-scoped token",
        _ => return None,
    })
}

/// Turn a non-success response into an error.
pub fn from_response(resp: &Response, key: &str) -> StorageError {
    let code = error_code(&resp.body);
    if let Some(fix) = code.as_deref().and_then(credential_fix) {
        return StorageError::Credentials {
            code: code.unwrap_or_default(),
            fix,
        };
    }
    match (resp.status, code) {
        (403, None) => StorageError::Credentials {
            code: "Forbidden".into(),
            fix: "the provider refused the credentials (no detail on HEAD); re-check the \
                  bucket's access key id and secret in the admin GUI (Keys)",
        },
        (404, Some(c)) if c == "NoSuchUpload" => StorageError::Remote {
            status: 404,
            code: c,
        },
        (404, _) => StorageError::NotFound(key.to_string()),
        (status, code) => StorageError::Remote {
            status,
            code: code.unwrap_or_else(|| "Unknown".into()),
        },
    }
}

/// Egress failures: policy refusals (allowlist, ledger cap) vs transport trouble.
pub fn from_egress(e: EgressError) -> StorageError {
    if e.is_refusal() {
        StorageError::Refused(e.to_string())
    } else {
        StorageError::Transport(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{credential_fix, error_code};

    #[test]
    fn code_is_extracted_and_sanitized() {
        let x = b"<?xml version=\"1.0\"?><Error><Code>SignatureDoesNotMatch</Code></Error>";
        assert_eq!(error_code(x).as_deref(), Some("SignatureDoesNotMatch"));
        assert_eq!(error_code(b"<Code>a<b</Code>"), None);
        assert_eq!(error_code(b"not xml"), None);
        assert!(credential_fix("InvalidAccessKeyId")
            .unwrap()
            .contains("admin GUI"));
        assert!(credential_fix("NoSuchKey").is_none());
    }
}
