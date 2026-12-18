//! Lilith kernel. Features (W1-41): none = `config` + `events` + consts (std + toml);
//! `store` adds `audit`, `jobs`, `limits` (SQLite, no async); `server` (default) adds
//! `http`, `plugins`, `packs`, `mcp` and the rate-limit layer.

#[cfg(feature = "store")]
pub mod audit;
pub mod config;
pub mod events;
#[cfg(feature = "server")]
pub mod http;
#[cfg(feature = "store")]
pub mod jobs;
#[cfg(feature = "store")]
pub mod limits;
pub mod log;
mod log_time;
#[cfg(feature = "server")]
pub mod mcp;
#[cfg(feature = "server")]
pub mod packs;
#[cfg(feature = "server")]
pub mod plugins;

/// Plugin manifest API version understood by this kernel.
pub const PLUGIN_API: u32 = 1;

/// Tiers of extension, cheapest and safest first (docs/PLAN.md section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Kernel,
    Compiled,
    Pack,
    Sandboxed,
}

/// Bucket purposes with a fixed naming rule: `<product>-<purpose>`.
pub const BUCKET_PURPOSES: [&str; 4] = ["media", "dl", "backups", "private"];

/// Derive a bucket name, or explain why the product slug is not usable.
pub fn bucket_name(product: &str, purpose: &str) -> Result<String, String> {
    if !BUCKET_PURPOSES.contains(&purpose) {
        return Err(format!("unknown purpose: {purpose}"));
    }
    let ok = !product.is_empty()
        && product
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !product.starts_with('-')
        && !product.ends_with('-');
    let name = format!("{product}-{purpose}");
    if !ok || name.len() < 3 || name.len() > 63 {
        return Err(format!("bad product slug for a bucket: {product:?}"));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_rule() {
        assert_eq!(bucket_name("nocturne", "media").unwrap(), "nocturne-media");
        assert!(bucket_name("Nocturne", "media").is_err());
        assert!(bucket_name("nocturne", "misc").is_err());
        assert!(bucket_name("-x", "dl").is_err());
    }
}
