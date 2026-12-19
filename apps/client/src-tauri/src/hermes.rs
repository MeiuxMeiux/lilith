//! Hermes in the desktop client: the shell's [`Updater`] seam backed by lilith-update.
//! Release public keys are embedded below (public halves only; the keeper adds one when
//! a release key exists). With none, updates are off and the status says so honestly.
//! Flow: the caller fetches `manifest.json` + `.sig` and the asset bytes (through
//! lilith-egress on the server side); [`Hermes::decide`] verifies and picks the offer;
//! [`Hermes::stage`] checks size + sha256 and writes the installer as a NEW file under
//! `<profile>/updates/<version>/`, never replacing anything.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lilith_update::rollout::in_rollout;
use lilith_update::{parse_key, stage, verify, Asset, Bundle, Error, Offer, VerifyingKey};
use meiux_shell::commands::UpdateHookStatus;
use meiux_shell::services::Updater;

/// Base64 Ed25519 public keys allowed to sign releases. Empty = updates off.
pub const RELEASE_KEYS: &[&str] = &[];
/// The channel this build follows.
pub const CHANNEL: &str = "stable";

/// The client's updater: verifies manifests and stages installers in the profile.
#[derive(Debug)]
pub struct Hermes {
    keys: Vec<VerifyingKey>,
    channel: String,
    install_id: String,
    profile: PathBuf,
    staged: Mutex<Option<PathBuf>>,
}

impl Hermes {
    /// The shipped updater: embedded keys, [`CHANNEL`].
    pub fn embedded(profile: &Path, install_id: &str) -> Result<Self, Error> {
        let keys = RELEASE_KEYS
            .iter()
            .map(|k| parse_key(k))
            .collect::<Result<_, _>>()?;
        Ok(Self::with_keys(keys, CHANNEL, profile, install_id))
    }

    pub fn with_keys(
        keys: Vec<VerifyingKey>,
        channel: &str,
        profile: &Path,
        install_id: &str,
    ) -> Self {
        Self {
            keys,
            channel: channel.to_string(),
            install_id: install_id.to_string(),
            profile: profile.to_path_buf(),
            staged: Mutex::new(None),
        }
    }

    /// Verify `raw`/`sig` and return this install's offer (newer, allowed by `min_from`,
    /// inside the rollout percent, with an asset for this system).
    pub fn decide(&self, raw: &[u8], sig: &[u8], current: &str, now: i64) -> Result<Offer, Error> {
        let m = verify(raw, sig, &self.keys, &self.channel, now)?;
        let offer = m.offer(current, std::env::consts::OS, std::env::consts::ARCH)?;
        if !in_rollout(&self.install_id, &m.version, m.rollout) {
            return Err(Error::NotInRollout);
        }
        Ok(offer)
    }

    /// HEARTH-09: the Hearth bundle (tray + lilithd, tunnel optional) from the same
    /// verified manifest, under the same rollout rule.
    pub fn decide_bundle(
        &self,
        raw: &[u8],
        sig: &[u8],
        current: &str,
        now: i64,
    ) -> Result<Bundle, Error> {
        let m = verify(raw, sig, &self.keys, &self.channel, now)?;
        let b = m.bundle(current, std::env::consts::OS, std::env::consts::ARCH)?;
        if !in_rollout(&self.install_id, &m.version, m.rollout) {
            return Err(Error::NotInRollout);
        }
        Ok(b)
    }

    /// Check `bytes` against the offer and stage them as a new file via
    /// [`lilith_update::stage()`] (`.part` -> hard link, never replaces); returns its path.
    pub fn stage(&self, offer: &Offer, bytes: &[u8]) -> Result<PathBuf, String> {
        let path = self.stage_asset(&offer.version.to_string(), &offer.asset, bytes)?;
        *self.staged.lock().map_err(|_| "update: lock poisoned")? = Some(path.clone());
        Ok(path)
    }

    /// Check and stage one asset (an installer or a bundle part) under `updates/<version>/`.
    pub fn stage_asset(&self, version: &str, a: &Asset, bytes: &[u8]) -> Result<PathBuf, String> {
        a.check(bytes).map_err(|e| e.to_string())?;
        let name = a
            .file_name()
            .ok_or("update: asset URL has no plain file name")?;
        let dir = self.profile.join("updates").join(version);
        stage(&dir, name, bytes).map_err(|e| format!("update: {e}"))
    }

    pub fn staged(&self) -> Option<PathBuf> {
        self.staged.lock().ok().and_then(|s| s.clone())
    }
}

impl Updater for Hermes {
    fn status(&self, current_version: &str) -> UpdateHookStatus {
        UpdateHookStatus {
            configured: !self.keys.is_empty(),
            current_version: current_version.to_owned(),
        }
    }

    /// The installer hand-off waits for signed builds (keeper gate); until then a staged,
    /// verified installer is reported, never run.
    fn quit_install(&self) -> Result<(), String> {
        if self.keys.is_empty() {
            return Err(meiux_shell::services::updater::NO_UPDATER.into());
        }
        match self.staged() {
            None => Err("no verified installer is staged".into()),
            Some(p) => Err(format!(
                "verified installer staged at {}; hand-off waits for signed builds",
                p.display()
            )),
        }
    }
}
