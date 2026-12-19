//! W6-02b + REL-20: the downloads page body. Text only from verified manifests, escaped;
//! per file: size, sha256, its detached signature (`<url>.sig`), an OS note where the
//! build is not code-signed; how to verify; the previous version kept for rollback.
//! Plain links (no native form controls), no inline script or style.

use lilith_update::{Asset, Manifest};

use crate::ui::esc;

/// The body for the switch state, the channel's manifest (if its signature verified) and
/// the previous release (if one is kept).
pub fn body(on: bool, channel: &str, m: Option<&Manifest>, prev: Option<&Manifest>) -> String {
    let main = match (on, m) {
        (false, _) => "<p class=\"hd-note\">Downloads are not open yet.</p>".to_string(),
        (true, None) => {
            "<p class=\"hd-note\">No release is published on this channel.</p>".to_string()
        }
        (true, Some(m)) => release(channel, m) + VERIFY + &previous(prev),
    };
    format!("<main class=\"hd-main\"><h1>Downloads</h1>{main}</main>")
}

const VERIFY: &str = "<section class=\"hd-verify\"><h2>How to verify</h2><ol>\
<li>Download the file, its <code>.sig</code> and the \
<a href=\"/downloads/release-keys.pub\">release public key</a>.</li>\
<li>Check the sha256 shown next to the file: <code>sha256sum &lt;file&gt;</code> \
(Windows PowerShell: <code>Get-FileHash &lt;file&gt; -Algorithm SHA256</code>).</li>\
<li>Check the signature with OpenSSL (Ed25519): \
<code>openssl pkeyutl -verify -pubin -inkey release.pub.pem -rawin -in &lt;file&gt; \
-sigfile &lt;file&gt;.sig.bin</code>, after <code>openssl base64 -d -A -in &lt;file&gt;.sig \
-out &lt;file&gt;.sig.bin</code>.</li></ol>\
<p class=\"hd-note\">The app itself checks the signed manifest before every update.</p></section>";

fn rows(m: &Manifest) -> String {
    let https = m.assets.iter().filter(|a| a.url.starts_with("https://"));
    https.map(row).collect()
}

fn row(a: &Asset) -> String {
    let os = if a.os.eq_ignore_ascii_case("windows") {
        "<span class=\"hd-os\">Not code-signed yet: Windows SmartScreen may warn \
         (More info, then Run anyway). Check the sha256 and signature first.</span>"
    } else {
        ""
    };
    format!(
        "<li class=\"hd-asset\"><a class=\"hd-get\" href=\"{u}\" rel=\"noopener\">{} {}</a>\
         <span class=\"hd-size\">{}</span><code class=\"hd-sum\">sha256 {}</code>\
         <a class=\"hd-sig\" href=\"{u}.sig\" rel=\"noopener\">signature</a>{os}</li>",
        esc(&a.os),
        esc(&a.arch),
        size(a.size),
        esc(&a.sha256),
        u = esc(&a.url),
    )
}

fn release(channel: &str, m: &Manifest) -> String {
    let notes = if m.notes.is_empty() {
        String::new()
    } else {
        format!("<p class=\"hd-notes\">{}</p>", esc(&m.notes))
    };
    format!(
        "<p class=\"hd-version\">{} on {}</p>{notes}<ul class=\"hd-list\">{}</ul>\
         <p class=\"hd-note\">Signed manifest: \
         <a href=\"/downloads/{c}/manifest.json\">/downloads/{c}/manifest.json</a>.</p>",
        esc(&m.version),
        esc(channel),
        rows(m),
        c = esc(channel)
    )
}

fn previous(prev: Option<&Manifest>) -> String {
    let Some(p) = prev else {
        return String::new();
    };
    format!(
        "<section class=\"hd-prev\"><h2>Previous version</h2>\
         <p class=\"hd-note\">{}, kept for rollback.</p><ul class=\"hd-list\">{}</ul></section>",
        esc(&p.version),
        rows(p)
    )
}

fn size(n: u64) -> String {
    match n {
        n if n >= 1 << 20 => format!("{:.1} MB", n as f64 / f64::from(1u32 << 20)),
        n if n >= 1 << 10 => format!("{} KB", n >> 10),
        n => format!("{n} B"),
    }
}

#[cfg(test)]
mod tests {
    fn m(v: &str, os: &str) -> lilith_update::Manifest {
        let j = format!(
            r#"{{"channel":"stable","version":"{v}","released":1,"expires":2,
            "notes":"Nocturne <b>fixes</b>","assets":[{{"os":"{os}","arch":"x86_64",
            "url":"https://dl.nocturne.example/n-{v}","sha256":"ab","size":2097152}}]}}"#
        );
        serde_json::from_str(&j).unwrap()
    }

    #[test]
    fn manifest_text_is_escaped() {
        let html = super::body(true, "stable", Some(&m("v1.2.0", "linux")), None);
        assert!(html.contains("v1.2.0 on stable") && html.contains("2.0 MB"));
        assert!(html.contains("Nocturne &lt;b>fixes&lt;/b>"), "{html}");
        assert!(!html.contains("<script") && !html.contains("style="));
        assert!(!html.contains("Previous version") && !html.contains("SmartScreen"));
    }

    #[test]
    fn sig_link_os_note_verify_and_previous() {
        let (cur, old) = (m("v1.2.0", "windows"), m("v1.1.0", "linux"));
        let html = super::body(true, "stable", Some(&cur), Some(&old));
        assert!(html.contains("href=\"https://dl.nocturne.example/n-v1.2.0.sig\""));
        assert!(
            html.contains("SmartScreen")
                && html.contains("How to verify")
                && html.contains("Get-FileHash")
        );
        assert!(html.contains("href=\"/downloads/release-keys.pub\""));
        assert!(html.contains("v1.1.0, kept for rollback") && html.contains("n-v1.1.0\""));
        let off = super::body(false, "stable", Some(&cur), Some(&old));
        assert!(!off.contains("v1.1.0"), "{off}");
    }
}
