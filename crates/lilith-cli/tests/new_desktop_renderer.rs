//! BETA-NEW-02: the `--profile desktop` renderer (apps/desktop/web) uses the `li-*` kit and
//! tokens only: no native select/checkbox/radio, no inline script/style/handlers, no raw
//! colors, no third-party origins. Split from new_desktop_profile.rs (150-line cap).
mod common;
use common::*;
use std::path::Path;

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn renderer_uses_kit_and_tokens_only() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("n");
    let (code, v) = new_json(&dir, &["--profile", "desktop"]);
    assert_eq!(code, 0, "{v}");
    let web = dir.join("apps/desktop/web");
    for f in files(&web) {
        let t = read(&f).to_lowercase();
        let n = f.display();
        let native = ["<select", "type=\"checkbox\"", "type=\"radio\""];
        for bad in native
            .into_iter()
            .chain(["style=", "<style", "javascript:"])
        {
            assert!(!t.contains(bad), "{n}: {bad}");
        }
        let handler = t
            .split_whitespace()
            .any(|w| w.starts_with("on") && w.contains('='));
        assert!(!handler, "{n}: inline handler");
        assert!(
            !t.contains("http://") && !t.contains("https://"),
            "{n}: third-party origin"
        );
        assert!(!t.contains("rgb(") && !t.contains("hsl("), "{n}: raw color");
        assert!(
            !t.split(|c: char| !c.is_ascii_alphanumeric() && c != '#')
                .any(is_hex_color),
            "{n}: raw hex color"
        );
        for s in t.split("<script").skip(1) {
            let open = s.split('>').next().unwrap_or("");
            assert!(open.contains("src=\"kit/"), "{n}: inline or foreign script");
        }
        for tag in t.split('<').skip(1) {
            let name = tag
                .split(|c: char| c.is_whitespace() || c == '>')
                .next()
                .unwrap_or("");
            if name.contains('-') {
                assert!(
                    name.trim_start_matches('/').starts_with("li-"),
                    "{n}: <{name}>"
                );
            }
        }
    }
}

fn is_hex_color(w: &str) -> bool {
    let h = w.strip_prefix('#').unwrap_or("");
    matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}
