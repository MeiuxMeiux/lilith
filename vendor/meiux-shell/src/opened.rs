// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! macOS opens a document by Apple Event, never by argv: a Finder
//! double-click (cold start or running) arrives as `RunEvent::Opened` with
//! `file://` URLs. shell.rs turns them into paths for `App::opened_files`;
//! this pure half runs on every OS so Linux tests cover it.

use std::path::PathBuf;

use url::Url;

/// The local paths among `urls`, in order. Non-`file` schemes (a deep link)
/// and URLs naming no local path are dropped.
pub fn file_paths(urls: &[Url]) -> Vec<PathBuf> {
    urls.iter().filter(|u| u.scheme() == "file").filter_map(|u| u.to_file_path().ok()).collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn file_urls_become_paths_and_other_schemes_drop() {
        let urls = [
            Url::parse("file:///tmp/u/Song%20One.nocturne-recipe").unwrap(),
            Url::parse("nocturne://open?x=1").unwrap(),
            Url::parse("https://example.invalid/a.nocturne-recipe").unwrap(),
            Url::parse("file:///tmp/b.wav").unwrap(),
        ];
        let want = [PathBuf::from("/tmp/u/Song One.nocturne-recipe"), PathBuf::from("/tmp/b.wav")];
        assert_eq!(file_paths(&urls), want);
        assert!(file_paths(&[]).is_empty());
    }

    #[test]
    fn a_file_url_with_a_remote_host_is_not_local() {
        let remote = Url::parse("file://server.invalid/share/a.nocturne-recipe").unwrap();
        assert!(file_paths(&[remote]).is_empty());
    }
}
