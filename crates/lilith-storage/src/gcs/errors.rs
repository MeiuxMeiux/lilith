//! GCS wording for credential errors: HMAC keys belong to a service account, so the
//! fixes point at Cloud Storage settings, not S3-style bucket tokens. Codes unchanged.

use crate::StorageError;

/// What a human should do about a credential-class code on GCS.
pub fn gcs_fix(code: &str) -> Option<&'static str> {
    Some(match code {
        "SignatureDoesNotMatch" => {
            "the HMAC secret does not match the access id; re-enter the bucket's HMAC \
             secret in the admin GUI (Keys), and check the server clock is in sync"
        }
        "InvalidAccessKeyId" | "InvalidSecurity" => {
            "the HMAC access id is unknown, inactive or deleted; create an HMAC key for \
             the bucket's service account (Cloud Storage settings, Interoperability) and \
             re-enter both values in the admin GUI (Keys)"
        }
        "AccessDenied" => {
            "the HMAC key is valid but its service account lacks object access on this \
             bucket; grant it object read/write on the bucket only"
        }
        "RequestTimeTooSkewed" => "the server clock is off by more than 15 minutes; sync NTP",
        _ => return None,
    })
}

/// Re-word credential errors for GCS (and lift GCS-only codes such as
/// `InvalidSecurity` to [`StorageError::Credentials`]); all else passes through.
pub fn reword(e: StorageError) -> StorageError {
    match e {
        StorageError::Credentials { code, fix } => {
            let fix = gcs_fix(&code).unwrap_or(fix);
            StorageError::Credentials { code, fix }
        }
        StorageError::Remote { status, code } => match gcs_fix(&code) {
            Some(fix) => StorageError::Credentials { code, fix },
            None => StorageError::Remote { status, code },
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::{gcs_fix, reword};
    use crate::StorageError;

    #[test]
    fn credential_errors_get_gcs_wording() {
        let e = StorageError::Remote {
            status: 403,
            code: "InvalidSecurity".into(),
        };
        let msg = reword(e).to_string();
        assert!(msg.contains("Interoperability") && msg.contains("admin GUI (Keys)"));
        assert!(gcs_fix("NoSuchKey").is_none());
        let s3 = StorageError::Credentials {
            code: "AccessDenied".into(),
            fix: "s3 wording",
        };
        assert!(reword(s3).to_string().contains("service account"));
        let nf = reword(StorageError::NotFound("img/x".into()));
        assert!(matches!(nf, StorageError::NotFound(_)));
    }
}
