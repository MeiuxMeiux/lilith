//! Mailboxes: routing by recipient (plus-tags, Cc, domain), catch-all, unknown address,
//! attachments typed by content, idempotent retries, the 16 MB inbound cap, per-address
//! scope, and legacy `mail_inbox` rows kept readable across the v6 migration.

mod boxes_fx;

use boxes_fx::Bx;
use mail::boxes::{attach, scope};
use mail::hooks::Reply;

#[test]
fn routes_by_recipient_with_plus_tags_and_cc() {
    let bx = Bx::new();
    assert_eq!(bx.post("first.json", 0), Reply::Accepted);
    assert_eq!(bx.post("reply_refs.json", 1), Reply::Accepted);
    assert_eq!(bx.post("cc_route.json", 2), Reply::Accepted);
    let r = bx.routed();
    assert_eq!((r[0].0.as_str(), r[0].1.as_str()), ("bookings", "gig"));
    assert_eq!(
        (r[1].0.as_str(), r[1].1.as_str()),
        ("bookings", ""),
        "case folded"
    );
    assert_eq!(r[2].0, "press", "Cc on the product domain routes");
    let fwd: Vec<(String,)> = bx.rows("SELECT forward_state FROM mail_messages ORDER BY id");
    let fwd: Vec<&str> = fwd.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(fwd, ["none", "none", "pending"], "press is a both address");
}

#[test]
fn unknown_and_foreign_domain_go_to_the_catch_all() {
    let bx = Bx::new();
    bx.post("unknown.json", 0);
    bx.post("foreign_domain.json", 1);
    let who: Vec<String> = bx.routed().into_iter().map(|r| r.0).collect();
    assert_eq!(who, ["info", "info"], "bookings@elsewhere is not bookings@");
}

#[test]
fn without_a_catch_all_unknown_mail_stays_in_the_inbox_only() {
    let bx = Bx::new();
    bx.sql("UPDATE mail_addresses SET active = 0 WHERE is_catch_all = 1");
    assert_eq!(bx.post("unknown.json", 0), Reply::Accepted);
    assert!(bx.routed().is_empty());
    let n: Vec<(i64,)> = bx.rows("SELECT count(*) FROM mail_inbox");
    assert_eq!(n[0].0, 1, "nothing is lost");
}

type Att = (String, String, String, String);

#[test]
fn attachments_are_typed_by_content_and_retries_are_idempotent() {
    let bx = Bx::new();
    bx.post("first.json", 0);
    bx.post("first.json", 5);
    let n: Vec<(i64, i64)> =
        bx.rows("SELECT (SELECT count(*) FROM mail_messages), (SELECT count(*) FROM mail_threads)");
    assert_eq!(n[0], (1, 1));
    let a: Vec<Att> = bx.rows(
        "SELECT name, declared_type, content_type, coalesce(storage_key, refused)
         FROM mail_attachments ORDER BY idx",
    );
    let stored: Vec<(i64,)> =
        bx.rows("SELECT idx FROM mail_attachments WHERE storage_key IS NOT NULL ORDER BY idx");
    assert_eq!(stored, [(0,), (3,)]);
    assert_eq!(a.len(), 4);
    assert_eq!(
        (a[0].0.as_str(), a[0].2.as_str()),
        ("rider.pdf", "application/pdf")
    );
    assert!(bx.files.0.lock().unwrap()[&a[0].3].starts_with(b"%PDF-"));
    assert!(a[1].3.contains("not .png"), "{}", a[1].3);
    assert!(a[2].3.contains("not accepted (exe)"), "{}", a[2].3);
    assert_eq!(
        (a[3].1.as_str(), a[3].2.as_str()),
        ("application/pdf", "text/plain")
    );
    assert_eq!(
        bx.files.0.lock().unwrap().len(),
        2,
        "refused files keep no bytes"
    );
}

#[test]
fn attachment_checks() {
    assert_eq!(attach::safe_name("..\\..\\x<y>.pdf"), "x_y_.pdf");
    assert_eq!(attach::safe_name(" .. "), "file");
    let big = vec![b'a'; attach::FILE_CAP + 1];
    assert_eq!(attach::check("a.txt", &big, 0), Err("too big".into()));
    assert!(attach::check("a.txt", b"ok", attach::TOTAL_CAP).is_err());
    assert_eq!(attach::sniff(b"RIFF\0\0\0\0WEBPVP8 "), "image/webp");
    assert_eq!(
        attach::sniff(b"  <svg onload=x>"),
        "application/octet-stream"
    );
}

#[test]
fn read_scope_narrows_per_address() {
    let bx = Bx::new();
    bx.post("first.json", 0);
    bx.post("cc_route.json", 1);
    let ctx = bx.ctx();
    assert_eq!(
        scope::threads(&ctx, "user:7", 10).unwrap().len(),
        2,
        "no rows: all"
    );
    scope::grant(&ctx, "user:7", scope::READ, 2, 0).unwrap();
    scope::grant(&ctx, "user:7", scope::READ, 2, 0).unwrap();
    let t = scope::threads(&ctx, "user:7", 10).unwrap();
    assert_eq!(t.iter().map(|t| t.1).collect::<Vec<_>>(), [2], "press only");
    assert!(!scope::allows(&ctx, "user:7", scope::READ, 1).unwrap());
    assert!(
        scope::allows(&ctx, "user:7", scope::REPLY, 1).unwrap(),
        "per permission"
    );
    assert!(scope::grant(&ctx, "user:7", scope::ADDRESSES, 1, 0).is_err());
    let m = mail::Mail::default();
    let toml = lilith_sdk::Plugin::manifest(&m);
    for p in [
        "mail.addresses",
        "mail.read",
        "mail.reply",
        "storage:mail_files",
    ] {
        assert!(toml.contains(p), "{p}");
    }
}
