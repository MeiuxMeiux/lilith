//! BETA-SITE-02 + FOOTER-COPY: the footer brand and copy from the product's
//! `brand/brand.toml` (the file `lilith new` scaffolds), found beside the data dir:
//! `name` (top level or under `[brand]`) and `[footer]` `blurb` / `legal`, plain text.
//! Size-capped; a missing, oversized or unparsable file logs a warning (missing: nothing)
//! and every field stays empty, so the footer keeps the site name. Never fails boot.
//! `[head]` icon / manifest links: [`head`]; the `/brand/` files they name: [`files`].

pub(crate) mod files;
pub(crate) mod head;

use std::io::Read;
use std::path::Path;

/// Bytes read from brand.toml at most; a bigger file is ignored.
pub const MAX_BYTES: u64 = 16 * 1024;
/// Longest brand name kept (chars); a longer name ignores the file.
pub const MAX_NAME: usize = 80;
/// Longest footer blurb / legal line kept (chars); longer ignores the file.
pub const MAX_COPY: usize = 280;

/// What the footer shows; empty fields are left out (empty name = the site name).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Brand {
    pub name: String,
    pub blurb: String,
    pub legal: String,
}

/// The brand for the product whose data dir is `data_root`.
pub fn load(data_root: &Path) -> Brand {
    head::set(Vec::new());
    files::load(Path::new(""), &[]);
    let Some(product) = data_root.parent() else {
        return Brand::default();
    };
    let path = product.join("brand").join("brand.toml");
    if !path.is_file() {
        return Brand::default();
    }
    read(&path).unwrap_or_else(|e| {
        tracing::warn!(path = %path.display(), "brand.toml ignored: {e}");
        Brand::default()
    })
}

fn read(path: &Path) -> Result<Brand, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut text = String::new();
    f.take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() as u64 > MAX_BYTES {
        return Err(format!("over {MAX_BYTES} bytes"));
    }
    let links = head::parse(&text);
    files::load(path.parent().unwrap_or(path), &links); // /brand/{file}
    head::set(links);
    parse(&text)
}

/// The fields from brand.toml text (lilithd has no TOML parser): basic strings without
/// escapes only, trimmed, capped, no control chars. Other keys and tables are skipped;
/// the first occurrence of a field wins.
pub fn parse(text: &str) -> Result<Brand, String> {
    let mut b = Brand::default();
    let mut seen = [false; 3];
    let mut table = String::new();
    for line in text.lines().map(str::trim) {
        if let Some(t) = line.strip_prefix('[') {
            table = t.trim_end_matches(']').trim().to_string();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (i, slot, max) = match (table.as_str(), k.trim()) {
            ("" | "brand", "name") => (0, &mut b.name, MAX_NAME),
            ("footer", "blurb") => (1, &mut b.blurb, MAX_COPY),
            ("footer", "legal") => (2, &mut b.legal, MAX_COPY),
            _ => continue,
        };
        if !seen[i] {
            seen[i] = true;
            *slot = plain(k.trim(), v, max)?;
        }
    }
    Ok(b)
}

/// One `"..."` value: no quotes/backslashes inside, at most `max` chars, no controls.
fn plain(key: &str, v: &str, max: usize) -> Result<String, String> {
    let v = v.trim();
    let inner = v.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
    let s = inner.ok_or_else(|| format!("{key} is not a plain string"))?;
    if s.contains(['"', '\\']) || s.chars().count() > max {
        return Err(format!("{key} has escapes or is too long"));
    }
    if s.chars().any(char::is_control) {
        return Err(format!("{key} has control characters"));
    }
    Ok(s.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_fields_and_falls_back_on_anything_odd() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        assert_eq!(load(&data), Brand::default(), "no brand dir = site name");
        std::fs::create_dir(t.path().join("brand")).unwrap();
        let file = t.path().join("brand/brand.toml");
        let ok = "name = \" Lilith \"\n[palette]\nbg = \"#000\"\n[footer]\nblurb = \" B \"\n";
        std::fs::write(&file, ok).unwrap();
        let b = load(&data);
        assert_eq!(
            (b.name.as_str(), b.blurb.as_str(), b.legal.as_str()),
            ("Lilith", "B", "")
        );
        std::fs::write(&file, "[brand]\nname = \"Nocturne\"\n").unwrap();
        assert_eq!(load(&data).name, "Nocturne", "scaffold shape");
        let long = format!("[footer]\nlegal = \"{}\"", "x".repeat(MAX_COPY + 1));
        for bad in [
            "name = ",
            "name = \"a\\u0007b\"",
            "name = \"a\" # c",
            "name = \"N\"\n[footer]\nblurb = <b>",
            long.as_str(),
        ] {
            std::fs::write(&file, bad).unwrap();
            assert_eq!(load(&data), Brand::default(), "{bad}");
        }
        std::fs::write(&file, "tagline = \"x\"").unwrap();
        assert_eq!(load(&data), Brand::default());
        let big = format!("name = \"x\"\n#{}\n", "y".repeat(MAX_BYTES as usize));
        std::fs::write(&file, big).unwrap();
        assert_eq!(load(&data), Brand::default(), "over the cap");
    }
}
