//! Human-readable doctor output.

use serde_json::Value;

/// Human lines for a doctor result (shared with `doctor web`).
pub(super) fn print(d: &Value) {
    for c in d["checks"].as_array().into_iter().flatten() {
        let s = c["status"].as_str().unwrap_or("").to_uppercase();
        println!(
            "{s:4} {}: {}",
            c["id"].as_str().unwrap_or(""),
            c["detail"].as_str().unwrap_or("")
        );
        if let Some(f) = c["fix"].as_str() {
            println!("     fix: {f}");
        }
    }
}
