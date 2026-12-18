//! BETA-REL-01b publish staging: every target path resolves inside the inbox
//! ([`super::inbox`]), is hashed, the release validated, then copied into the
//! content-addressed store (a hash change between hash and copy is refused).

use lilith_plugin_releases::files::hash_file;
use lilith_plugin_releases::{Artifact, NewRelease};
use serde::Deserialize;

use super::admin::St;
use super::inbox::{base, resolve};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Target {
    os: String,
    arch: String,
    path: String,
    file_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Publish {
    channel: String,
    version: String,
    #[serde(default)]
    notes: String,
    targets: Vec<Target>,
}

/// Resolve, hash, validate, then copy every target in; `Err` is the refusal word.
pub(super) fn stage(st: &St, b: Publish) -> Result<NewRelease, &'static str> {
    let mut srcs = Vec::with_capacity(b.targets.len());
    let mut artifacts = Vec::with_capacity(b.targets.len());
    for t in b.targets {
        let src = resolve(&st.inbox, &t.path)?;
        let (sha256, size) = hash_file(&src).map_err(|_| "path")?;
        let file_name = t.file_name.unwrap_or_else(|| base(&src));
        artifacts.push(Artifact {
            os: t.os,
            arch: t.arch,
            file_name,
            size,
            sha256,
        });
        srcs.push(src);
    }
    let r = NewRelease {
        channel: b.channel,
        version: b.version,
        notes: b.notes,
        artifacts,
    };
    r.check().map_err(|e| match e {
        lilith_plugin_releases::Error::Bad(w) => w,
        _ => "release",
    })?;
    for (src, a) in srcs.iter().zip(&r.artifacts) {
        match st.files.add(src) {
            Ok((sha, _)) if sha == a.sha256 => {}
            Ok(_) => return Err("changed"),
            Err(_) => return Err("copy"),
        }
    }
    Ok(r)
}
