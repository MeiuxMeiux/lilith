// Nocturne demo crate: near misses that must not trip the guards.
pub const PRUNE: &str = "DELETE FROM sessions WHERE expires_at < ?1;";
pub fn log_level() -> Option<String> { std::env::var("NOCTURNE_LOG").ok() }
pub fn tmp() -> std::io::Result<()> { std::fs::remove_file("export.tmp") }
