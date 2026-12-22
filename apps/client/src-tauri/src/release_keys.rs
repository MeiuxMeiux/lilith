//! The release public keys as a build input: build.rs reads the file and writes
//! `RELEASE_KEYS`; hermes.rs includes that. The same format as the server's
//! `release-keys.pub`: one base64 key per line, `#` comments, at most 4 KiB. A missing
//! file or no key line = updates off; any bad line stops the build.

use std::path::Path;

const MAX: usize = 4096;

pub fn read(file: &Path) -> Result<Vec<String>, String> {
    let at = |why: &str| format!("{}: {why}", file.display());
    let text = match std::fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(at(&e.to_string())),
        Ok(b) if b.len() > MAX => return Err(at("over 4 KiB")),
        Ok(b) => String::from_utf8(b).map_err(|_| at("not text"))?,
    };
    if text.contains("PRIVATE") {
        return Err(at("holds a private key; only public halves belong here"));
    }
    let mut keys: Vec<String> = Vec::new();
    for (n, line) in text.lines().map(str::trim).enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if lilith_update::parse_key(line).is_err() {
            return Err(at(&format!("line {} is not a public key", n + 1)));
        }
        if !keys.iter().any(|k| k == line) {
            keys.push(line.to_owned());
        }
    }
    Ok(keys)
}
