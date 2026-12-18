//! Attachments: decoded, size-capped, typed by their first bytes (the sender's type is
//! kept for display only), stored by SHA-256 in the `mail_files` bucket. A file whose
//! bytes do not match an allowed kind keeps a row with the reason and no bytes; nothing
//! is ever executed or served as HTML. Without a wired bucket the row says so.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::b64;

/// Bucket the bytes go to (`storage:mail_files`).
pub const BUCKET: &str = "mail_files";
/// Largest single file, and all files of one message together (decoded bytes).
pub const FILE_CAP: usize = 10 * 1024 * 1024;
pub const TOTAL_CAP: usize = 12 * 1024 * 1024;

/// Extension -> the content types its bytes may sniff as.
const ALLOWED: &[(&str, &[&str])] = &[
    ("pdf", &["application/pdf"]),
    ("jpg", &["image/jpeg"]),
    ("jpeg", &["image/jpeg"]),
    ("png", &["image/png"]),
    ("gif", &["image/gif"]),
    ("webp", &["image/webp"]),
    ("txt", &["text/plain"]),
    ("md", &["text/plain"]),
    ("csv", &["text/plain"]),
    ("doc", &["application/msword"]),
    ("docx", &["application/zip"]),
    ("xlsx", &["application/zip"]),
    ("odt", &["application/zip"]),
];

/// The content type `data` shows by its first bytes.
pub fn sniff(data: &[u8]) -> &'static str {
    let magic: &[(&[u8], &str)] = &[
        (b"%PDF-", "application/pdf"),
        (b"\xFF\xD8\xFF", "image/jpeg"),
        (b"\x89PNG\r\n\x1A\n", "image/png"),
        (b"GIF87a", "image/gif"),
        (b"GIF89a", "image/gif"),
        (b"PK\x03\x04", "application/zip"),
        (b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", "application/msword"),
    ];
    if let Some((_, t)) = magic.iter().find(|(m, _)| data.starts_with(m)) {
        return t;
    }
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return "image/webp";
    }
    let text = std::str::from_utf8(data).is_ok_and(|s| !s.contains('\0'));
    let markup = data.trim_ascii_start().starts_with(b"<");
    if text && !markup {
        "text/plain"
    } else {
        "application/octet-stream"
    }
}

/// A readable, harmless file name.
pub fn safe_name(n: &str) -> String {
    let base = n.rsplit(['/', '\\']).next().unwrap_or_default();
    let bad = |c: char| c.is_control() || "<>:\"|?*".contains(c);
    let s: String = base.chars().map(|c| if bad(c) { '_' } else { c }).collect();
    let s = s.trim().trim_start_matches('.');
    let s: String = s.chars().take(150).collect();
    if s.is_empty() {
        "file".into()
    } else {
        s
    }
}

/// Type a file by its bytes against its extension: Ok(type) or Err(reason).
pub fn check(name: &str, data: &[u8], total: usize) -> Result<&'static str, String> {
    if data.len() > FILE_CAP {
        return Err("too big".into());
    }
    if total + data.len() > TOTAL_CAP {
        return Err("message files over the total cap".into());
    }
    let ext = name.rsplit_once('.').map(|p| p.1.to_ascii_lowercase());
    let ext = ext.unwrap_or_default();
    let Some((_, ok)) = ALLOWED.iter().find(|(e, _)| *e == ext) else {
        return Err(format!(
            "file kind not accepted ({})",
            if ext.is_empty() { "-" } else { &ext }
        ));
    };
    let got = sniff(data);
    ok.contains(&got)
        .then_some(got)
        .ok_or_else(|| format!("content is {got}, not .{ext}"))
}

/// Store every attachment of message `mid` (idempotent per index).
pub fn store_all<H>(ctx: &Ctx<'_, H>, mid: i64, v: &Value, now_ms: i64) -> Result<(), CapError> {
    let mut total = 0usize;
    for (i, a) in v["Attachments"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let name = safe_name(a["Name"].as_str().unwrap_or_default());
        let declared =
            crate::hooks::inbound::clip(a["ContentType"].as_str().unwrap_or_default(), 200);
        let data = b64::decode(a["Content"].as_str().unwrap_or_default());
        let (size, sha, typed) = match &data {
            Some(d) => (d.len(), hex(&Sha256::digest(d)), check(&name, d, total)),
            None => (0, String::new(), Err("content is not base64".into())),
        };
        let (ctype, key, refused) = match (typed, &data) {
            (Ok(t), Some(d)) => {
                total += d.len();
                let key = format!("att/{sha}");
                match ctx.bucket(BUCKET).and_then(|b| b.put(&key, d)) {
                    Ok(()) => (t, Some(key), None),
                    Err(_) => (t, None, Some("storage unavailable".to_string())),
                }
            }
            (Err(r), _) => ("", None, Some(r)),
            (Ok(_), None) => ("", None, Some("no content".to_string())),
        };
        let (idx, size) = (i as i64, size as i64);
        ctx.execute(
            "INSERT INTO mail_attachments (message_id, idx, name, declared_type, content_type,
                size, sha256, storage_key, refused, created_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (message_id, idx) DO NOTHING",
            &[
                &mid, &idx, &name, &declared, &ctype, &size, &sha, &key, &refused, &now_ms,
            ],
        )?;
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
