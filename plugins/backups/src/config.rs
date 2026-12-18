//! Backup config: which database, which age recipient (the owner's PUBLIC key), and
//! where the temporary snapshot lives. No private key is ever accepted here.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::{Error, Result};

/// The owner's classic age x25519 recipient. age 0.13 deprecates it for NEW recipients
/// (not post-quantum); kept so every existing `age1...` owner key and every backup
/// sealed before keeps working. A move to `age::pq` is a format change: its own card.
#[expect(deprecated, reason = "existing owner recipients stay valid (REL-24b)")]
pub(crate) type Recipient = age::x25519::Recipient;

/// Where and to whom a backup is sealed.
#[derive(Clone)]
pub struct Config {
    pub(crate) db: PathBuf,
    pub(crate) recipient: Recipient,
    pub(crate) work_dir: Option<PathBuf>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("db", &self.db)
            .field("recipient", &self.recipient.to_string())
            .field("work_dir", &self.work_dir)
            .finish()
    }
}

impl Config {
    /// `db` is the live database file (only ever opened read-only for the snapshot);
    /// `recipient` is an `age1...` public key. A secret key is refused outright.
    pub fn new(db: impl AsRef<Path>, recipient: &str) -> Result<Self> {
        let recipient = recipient.trim();
        if recipient.to_ascii_uppercase().starts_with("AGE-SECRET-KEY") {
            return Err(Error::Config(
                "an age SECRET key was given; pass the public age1... recipient",
            ));
        }
        let recipient = Recipient::from_str(recipient)
            .map_err(|_| Error::Config("recipient is not an age1... x25519 public key"))?;
        Ok(Self {
            db: db.as_ref().to_path_buf(),
            recipient,
            work_dir: None,
        })
    }

    /// Put the temporary snapshot directory under `dir` (default: the system temp dir).
    /// The snapshot is plaintext, so pick a private, local directory.
    #[must_use]
    pub fn work_dir(mut self, dir: impl AsRef<Path>) -> Self {
        self.work_dir = Some(dir.as_ref().to_path_buf());
        self
    }

    /// The configured recipient, as `age1...`.
    pub fn recipient(&self) -> String {
        self.recipient.to_string()
    }
}
