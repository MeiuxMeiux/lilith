/// Why a manifest or offer was refused. Every refusal means "do not install".
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("update: this build carries no release key, so updates are off")]
    NoKeys,
    #[error("update: a release key is not 32 bytes of base64")]
    BadKey,
    #[error("update: manifest signature does not match any release key")]
    Signature,
    #[error("update: manifest is not valid: {0}")]
    Parse(String),
    #[error("update: manifest is for another channel")]
    Channel,
    #[error("update: manifest has expired (stale or replayed release host)")]
    Expired,
    #[error("update: manifest lifetime exceeds the cap (expires too long after released)")]
    LifeTooLong,
    #[error("update: manifest is released in the future (clock skew or forged date)")]
    FromFuture,
    #[error("update: version is not vMAJOR.MINOR.PATCH")]
    BadVersion,
    #[error("update: rollout percent must be 0..=100")]
    BadRollout,
    #[error("update: offered version is not newer than the running one (rollback refused)")]
    NotNewer,
    #[error("update: running version is older than min_from {0}; install by hand")]
    BelowMinFrom(String),
    #[error("update: this install is not in the release's rollout yet")]
    NotInRollout,
    #[error("update: download does not match the manifest's size and sha256")]
    Mismatch,
    #[error("update: no download for this system in the manifest")]
    NoAsset,
    #[error("update: bundle part {0:?} is unknown or listed twice")]
    BadPart(String),
}
