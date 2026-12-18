//! Absolute URLs come only from the configured base: `Base::parse` accepts a plain
//! `http(s)://host[:port][/prefix]` (lowercase, no userinfo, query or fragment), and
//! node paths are joined segment by segment with every byte outside `A-Za-z0-9-_`
//! percent-encoded. Feed and sitemap URLs never contain request-supplied text.

use super::DiscoverError;

/// Where the plugin's routes mount on the site.
pub const MOUNT: &str = "/p/content";

/// A validated site base URL without a trailing slash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base(String);

fn host_ok(h: &str) -> bool {
    !h.is_empty()
        && !h.starts_with(['.', '-', ':'])
        && h.bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b':'))
}

fn seg_ok(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' | b'~'))
}

impl Base {
    /// Validate a configured base such as `https://nocturne.test`.
    pub fn parse(s: &str) -> Result<Self, DiscoverError> {
        let bad = || DiscoverError::BadBase(s.into());
        let t = s.strip_suffix('/').unwrap_or(s);
        let rest = t
            .strip_prefix("https://")
            .or_else(|| t.strip_prefix("http://"))
            .ok_or_else(bad)?;
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let path_ok = path.is_empty() || path.split('/').all(seg_ok);
        if !host_ok(host) || !path_ok {
            return Err(bad());
        }
        Ok(Self(t.into()))
    }

    /// The site home, `base/`.
    pub fn home(&self) -> String {
        format!("{}/", self.0)
    }

    /// A plugin route such as `base/p/content/rss.xml`.
    pub fn route(&self, file: &str) -> String {
        format!("{}{MOUNT}/{file}", self.0)
    }

    /// A node page from its slug path (`area/post`), each segment percent-encoded.
    pub fn page(&self, path: &str) -> String {
        format!("{}{}", self.0, encode(path))
    }

    /// A per-area plugin route: `base/p/content/area/<path>/<file>`.
    pub fn area_route(&self, path: &str, file: &str) -> String {
        format!("{}{MOUNT}/area{}/{file}", self.0, encode(path))
    }
}

/// `/seg/seg` with every byte outside `A-Za-z0-9-_` percent-encoded.
fn encode(path: &str) -> String {
    let mut out = String::new();
    for seg in path.split('/').filter(|s| !s.is_empty()) {
        out.push('/');
        for b in seg.bytes() {
            if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
                out.push(char::from(b));
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bases() {
        for ok in [
            "https://nocturne.test",
            "http://localhost:8080/",
            "https://n.test/blog",
        ] {
            assert!(Base::parse(ok).is_ok(), "{ok}");
        }
        for bad in [
            "nocturne.test",
            "javascript://x",
            "https://",
            "https://a@b.test",
            "https://N.test",
            "https://n.test/a/../b",
            "https://n.test?q=1",
            "https://n.test//evil.test",
        ] {
            assert!(Base::parse(bad).is_err(), "{bad}");
        }
        let b = Base::parse("https://nocturne.test/").unwrap();
        assert_eq!(
            b.page("notes/caf\u{e9}"),
            "https://nocturne.test/notes/caf%C3%A9"
        );
        assert_eq!(
            b.route("rss.xml"),
            "https://nocturne.test/p/content/rss.xml"
        );
    }
}
