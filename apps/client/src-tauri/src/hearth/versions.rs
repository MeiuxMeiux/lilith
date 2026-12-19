//! HEARTH-09c: release folders on disk. `<root>/versions/<v>/` holds one release's parts
//! (tray, lilithd, tunnel); `<root>/hearth.version` names the running release and the one
//! before it. A release folder is written once (an existing one is refused, never
//! replaced) and old folders stay, so a roll back has its binaries.

use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use lilith_update::bundle::PARTS;
use lilith_update::Version;

/// The pointer file: line 1 current, line 2 previous (may be empty).
pub const FILE: &str = "hearth.version";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub current: String,
    pub previous: Option<String>,
}

pub fn read(root: &Path) -> Result<Option<State>> {
    let text = match std::fs::read_to_string(root.join(FILE)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        r => r?,
    };
    let mut lines = text.lines().map(str::trim);
    let current = lines.next().filter(|v| Version::parse(v).is_ok());
    let Some(current) = current else {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "hearth.version: bad current",
        ));
    };
    let previous = lines.next().filter(|v| Version::parse(v).is_ok());
    Ok(Some(State {
        current: current.into(),
        previous: previous.map(Into::into),
    }))
}

/// Point at `s`: write a temp file then rename over the pointer (the pointer holds two
/// version names, no data).
pub fn write(root: &Path, s: &State) -> Result<()> {
    let tmp = root.join(format!("{FILE}.tmp"));
    let prev = s.previous.as_deref().unwrap_or("");
    std::fs::write(&tmp, format!("{}\n{prev}\n", s.current))?;
    std::fs::rename(&tmp, root.join(FILE))
}

pub fn dir(root: &Path, v: &str) -> PathBuf {
    root.join("versions").join(v)
}

/// A part's file inside a release folder (`.exe` on Windows).
pub fn exe(root: &Path, v: &str, part: &str) -> PathBuf {
    dir(root, v).join(format!("{part}{}", std::env::consts::EXE_SUFFIX))
}

/// Copy staged, checked parts into a NEW `versions/<v>/`; returns the folder.
/// Refuses a bad version, an unknown part and an existing folder. Does not switch.
pub fn install(root: &Path, v: &str, parts: &[(&str, &Path)]) -> Result<PathBuf> {
    if Version::parse(v).is_err() || parts.iter().any(|(p, _)| !PARTS.contains(p)) {
        return Err(Error::new(ErrorKind::InvalidInput, "bad version or part"));
    }
    std::fs::create_dir_all(root.join("versions"))?;
    let d = dir(root, v);
    std::fs::create_dir(&d)?; // AlreadyExists: a release folder is never replaced
    for (part, src) in parts {
        let to = exe(root, v, part);
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&to)?;
        std::io::copy(&mut std::fs::File::open(src)?, &mut out)?;
        out.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(d)
}

/// Make `v` (installed) current, the running one previous.
pub fn switch(root: &Path, v: &str) -> Result<State> {
    if !dir(root, v).is_dir() {
        return Err(Error::new(
            ErrorKind::NotFound,
            format!("{v} is not installed"),
        ));
    }
    let previous = read(root)?.map(|s| s.current).filter(|c| c != v);
    let s = State {
        current: v.into(),
        previous,
    };
    write(root, &s)?;
    Ok(s)
}
