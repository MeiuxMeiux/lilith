//! Install and uninstall. Files land in `<root>/<id>/<digest16>/` (content-addressed,
//! written once through a staging dir, never overwritten or deleted); the DB row is the
//! truth for which install is active. Skins must pass `lilith_skin::Pack::load` first.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_skin::FontCatalog;
use lilith_store::{Conn, Store};

use super::sign::{self, Signature, SIG_FILE};
use super::{db, scan, unzip, Installed, Kind, Manifest, Reject};

const MANIFEST: &str = "pack.toml";
const PAYLOAD: &str = "files/";
type Res<T> = Result<T, Reject>;

/// Installs packs under `root`. `trusted` holds Ed25519 public keys only.
#[derive(Debug, Clone)]
pub struct Installer {
    pub root: PathBuf,
    pub trusted: Vec<[u8; 32]>,
    /// Refuse unsigned packs and packs signed by keys outside `trusted`.
    pub require_trusted: bool,
    /// Font families skin packs may name (ui/kit/fonts/fonts.toml).
    pub fonts: FontCatalog,
}

/// Host work run inside the install/uninstall write tx (the audit row); an error rolls back.
pub type Hook<'a, T> = &'a dyn Fn(&Conn<'_>, &T) -> lilith_store::Result<()>;

/// Result of an uninstall: the row turned off and the install now active again, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uninstalled {
    pub removed: Installed,
    pub restored: Option<Installed>,
}

impl Installer {
    /// Validate `archive` fully, write its payload, record it active. Re-installing the
    /// active digest is a no-op that returns the current row.
    pub fn install(&self, store: &Store, archive: &[u8]) -> Result<Installed, Reject> {
        self.install_with(store, archive, &|_, _| Ok(()))
    }

    /// `install`, with `hook` run on the recorded row in its write tx (refusals never reach it).
    pub fn install_with(&self, s: &Store, archive: &[u8], hook: Hook<Installed>) -> Res<Installed> {
        let entries = unzip::read(archive)?;
        let man = entries
            .iter()
            .find(|e| e.name == MANIFEST)
            .ok_or_else(|| Reject::Manifest("pack.toml missing".into()))?;
        let text =
            std::str::from_utf8(&man.bytes).map_err(|_| Reject::Manifest("not utf-8".into()))?;
        let manifest = Manifest::parse(text)?;
        let signature = sign::check(&entries, &self.trusted)?;
        let trusted = matches!(signature, Signature::Signed { trusted: true, .. });
        if self.require_trusted && !trusted {
            return Err(Reject::Untrusted);
        }
        for e in &entries {
            if e.name == SIG_FILE {
                continue;
            }
            if e.name != MANIFEST && !e.name.starts_with(PAYLOAD) {
                return Err(Reject::Layout(e.name.clone()));
            }
            scan::check(&e.name, &e.bytes)?;
        }
        let digest = sign::hex(&sign::digest(&entries));
        if let Some(cur) = db::active(s, &manifest.id)? {
            if cur.digest == digest {
                return Ok(cur);
            }
        }
        let dir = self.root.join(&manifest.id).join(&digest[..16]);
        if !dir.is_dir() {
            let stage = self
                .root
                .join(".staging")
                .join(uuid::Uuid::new_v4().to_string());
            for e in entries.iter().filter(|e| e.name.starts_with(PAYLOAD)) {
                write_new(&stage, &e.name[PAYLOAD.len()..], &e.bytes)?;
            }
            fs::create_dir_all(&stage)?;
            if manifest.kind == Kind::Skin {
                lilith_skin::Pack::load(&stage, &self.fonts)
                    .map_err(|e| Reject::Skin(e.to_string()))?;
            }
            fs::create_dir_all(dir.parent().unwrap_or(&self.root))?;
            fs::rename(&stage, &dir)?;
        }
        let row = Installed {
            seq: 0,
            id: manifest.id,
            version: manifest.version,
            kind: manifest.kind.as_str().into(),
            name: manifest.name,
            digest,
            signer: signature.fingerprint().map(str::to_string),
            trusted,
            dir: dir.to_string_lossy().into_owned(),
            prev: None,
            state: "active".into(),
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        Ok(s.write(|c| {
            let r = db::record(c, &row, now)?;
            hook(c, &r)?;
            Ok(r)
        })?)
    }

    /// Turn off the active install of `id` and restore the one it replaced. Files and
    /// rows stay; user data written against the pack is never touched.
    pub fn uninstall(&self, store: &Store, id: &str) -> Result<Uninstalled, Reject> {
        self.uninstall_with(store, id, &|_, _| Ok(()))
    }

    /// `uninstall`, with `hook` run on the outcome in the same write tx.
    pub fn uninstall_with(&self, s: &Store, id: &str, hook: Hook<Uninstalled>) -> Res<Uninstalled> {
        let done = s.write(|c| {
            let Some((removed, restored)) = db::unrecord(c, id)? else {
                return Ok(None);
            };
            let u = Uninstalled { removed, restored };
            hook(c, &u).map(|()| Some(u))
        })?;
        done.ok_or_else(|| Reject::NotInstalled(id.into()))
    }
}

/// Create `root/rel` (parents included); refuses to replace an existing file.
fn write_new(root: &Path, rel: &str, bytes: &[u8]) -> Result<(), Reject> {
    if !unzip::safe_name(rel) {
        return Err(Reject::Traversal(rel.into()));
    }
    let path = root.join(rel);
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    use std::io::Write;
    fs::File::create_new(&path)?.write_all(bytes)?;
    Ok(())
}
