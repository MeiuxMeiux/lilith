//! W6-06b: the files the Listen page needs, all same origin. The kit bundle
//! (`<web>/ui/kit/dist/li-kit.js`, served under a content-hashed name) and the vendored
//! Vizeiux lite tier (`<web>/vendor/vizeiux`, only the files its MANIFEST.sha256 lists,
//! each hash checked at boot: a tampered file is left out). Audio comes from
//! `<data>/media/audio` (one flat folder, safe names only) with single byte ranges, so the
//! player can seek (listen_media.rs). Nothing is listed from or fetched off another origin.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use axum::http::header;
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};

/// Audio types the folder may hold (extension, content type).
const AUDIO: [(&str, &str); 6] = [
    ("mp3", "audio/mpeg"),
    ("ogg", "audio/ogg"),
    ("opus", "audio/ogg"),
    ("wav", "audio/wav"),
    ("flac", "audio/flac"),
    ("m4a", "audio/mp4"),
];
/// At most this many tracks on the page.
pub const MAX_TRACKS: usize = 200;

fn hex16(b: &[u8]) -> String {
    Sha256::digest(b)[..8]
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// The kit bundle (hashed name, bytes) and the verified Vizeiux files (path -> bytes).
#[derive(Debug, Default, Clone)]
pub struct Web {
    pub kit: Option<(String, Arc<[u8]>)>,
    pub viz: BTreeMap<String, Arc<[u8]>>,
}

impl Web {
    /// Read both from `root` (a missing piece is simply absent: the page says so).
    pub fn load(root: &Path) -> Self {
        let kit = std::fs::read(root.join("ui/kit/dist/li-kit.js"))
            .ok()
            .map(|b| (format!("li-kit.{}.js", hex16(&b)), b.into()));
        let dir = root.join("vendor/vizeiux");
        let manifest = std::fs::read_to_string(dir.join("MANIFEST.sha256")).unwrap_or_default();
        let mut viz = BTreeMap::new();
        for line in manifest.lines() {
            let Some((want, rel)) = line.split_once("  ") else {
                continue;
            };
            let rel = rel.trim().trim_start_matches("./");
            if rel.split('/').any(|p| p.is_empty() || p.starts_with('.')) {
                continue;
            }
            let Ok(bytes) = std::fs::read(dir.join(rel)) else {
                continue;
            };
            let got: String = Sha256::digest(&bytes)
                .iter()
                .map(|x| format!("{x:02x}"))
                .collect();
            if got == want.trim() {
                viz.insert(rel.to_string(), bytes.into());
            }
        }
        Self { kit, viz }
    }
}

/// A served file with its type and cache policy.
pub fn file(bytes: &Arc<[u8]>, path: &str, cache: &'static str) -> Response {
    let ct = match path.rsplit('.').next() {
        Some("js") => "text/javascript; charset=utf-8",
        _ => "text/plain; charset=utf-8",
    };
    let h = [(header::CONTENT_TYPE, ct), (header::CACHE_CONTROL, cache)];
    (h, bytes.to_vec()).into_response()
}

/// The content type for an audio file name with a safe shape, else `None`.
pub fn audio_type(name: &str) -> Option<&'static str> {
    let ok = (3..=120).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    ok.then(|| AUDIO.iter().find(|(e, _)| *e == ext).map(|(_, t)| *t))
        .flatten()
}

/// Track names in `<data>/media/audio`, sorted, safe names only, capped.
pub fn tracks(data: &Path) -> Vec<String> {
    let rd = std::fs::read_dir(data.join("media/audio"));
    let mut out: Vec<String> = rd
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| audio_type(n).is_some())
        .collect();
    out.sort();
    out.truncate(MAX_TRACKS);
    out
}
