//! The owner-run box for `lilith register`: says WHERE, warnings first, then the steps.

use serde_json::Value;

const BAR: &str = "+==============================================================+";

pub fn render(d: &Value, host: &str) -> String {
    let dom = d["domain"].as_str().unwrap_or("");
    let head = format!("|  OWNER RUNS THIS  --  WHERE: your DNS host + {host}");
    let mut l = vec![BAR.to_string(), format!("{head:<63}|"), BAR.to_string()];
    for w in d["warnings"].as_array().into_iter().flatten() {
        l.push(format!("  WARNING: {}", w.as_str().unwrap_or("")));
    }
    if d["kind"] == "root" {
        l.push(format!(
            "  1. buy {dom} (money: owner only), zone at your DNS host"
        ));
    }
    l.push("  2. add these rows (zone-file form):".into());
    for r in d["rows"].as_array().into_iter().flatten() {
        l.push(format!("       {}", r["line"].as_str().unwrap_or("")));
    }
    let www = if d["kind"] == "root" {
        format!(" and www.{dom}")
    } else {
        String::new()
    };
    l.push(format!(
        "  3. vhost on {host}: {dom}{www} -> 127.0.0.1:{}, deny dotfiles, certificate",
        d["port"]
    ));
    l.push(format!("  4. lilith deploy plan --host {host}"));
    l.push(format!("  5. {}", d["probe"].as_str().unwrap_or("")));
    l.push(format!(
        "  mail From: {}",
        d["mail_from"].as_str().unwrap_or("")
    ));
    l.join("\n")
}
