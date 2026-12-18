//! The Postmark token never shows up in requests, logs, audit rows or any database
//! byte on disk; the plugin only ever names the secret.

use crate::common;

use common::{block_on, msg, Fx, NOW, TOKEN};
use lilith_sdk::caps::HttpRequest;
use mail::send::{drain, enqueue, Limits, Stream};

fn files_under(dir: &std::path::Path) -> Vec<u8> {
    let mut all = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() && p.file_name().unwrap() != lilith_vault::MASTER_FILE {
            all.extend(std::fs::read(&p).unwrap());
        } else if p.is_dir() {
            all.extend(files_under(&p));
        }
    }
    all
}

fn contains(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[test]
fn token_never_in_requests_logs_audit_or_db() {
    let fx = Fx::new();
    let mut log = String::new();
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("t1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    enqueue(&fx.ctx(), &fx.sealer, &msg("t2", Stream::Broadcast), NOW).unwrap();
    log += &format!(
        "{:?}\n",
        block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW))
    );
    // A denial writes an audit row; its text must not carry the token either.
    let ctx = fx.ctx();
    log += &format!("{:?}\n", ctx.secret("other_secret").unwrap_err());
    log += &format!("{:?}\n", ctx.secret("postmark_server_token").unwrap());
    let off = HttpRequest::get("mail:send", "https://elsewhere.example/x");
    log += &format!("{:?}\n", block_on(ctx.http(off)).unwrap_err());
    log += &format!("{ctx:?}\n{:?}\n", fx.egress.seen.lock().unwrap());

    let audit = fx.audit.0.lock().unwrap().join("\n");
    assert!(audit.contains("plugin.cap.denied"), "denials were audited");
    let rows: Vec<(String, String, Option<String>, Option<String>)> = fx
        .store
        .read(|c| {
            let q = "SELECT idem_key, status, provider_id, last_error FROM mail_outbox";
            c.all(q, [])
        })
        .unwrap();
    let db = format!("{rows:?}");
    for (what, text) in [("log", &log), ("audit", &audit), ("outbox", &db)] {
        assert!(!text.contains(TOKEN), "token leaked into {what}");
    }
    let disk = files_under(fx.dir.path());
    assert!(!disk.is_empty());
    assert!(!contains(&disk, TOKEN), "token plaintext on disk");
    // The token reaches the wire only as the swapped secret header, never in plain
    // headers or bodies.
    for r in fx.egress.seen.lock().unwrap().iter() {
        let all = format!(
            "{:?}{}",
            r.headers,
            String::from_utf8_lossy(r.body.as_deref().unwrap())
        );
        assert!(!all.contains(TOKEN), "token in an outbound request");
        assert!(
            r.secrets.iter().all(|s| s.2),
            "secret header is the vault value"
        );
    }
}
