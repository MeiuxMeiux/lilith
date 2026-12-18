//! The evidence chain verifies and names a tampered row; ip/ua are stored only as
//! salted hashes; attestations need staff verify; the audited actions are recorded.

use crate::common;

use lilith_storage::{ObjectKey, ObjectStore};

#[test]
fn chain_verifies_and_a_tampered_row_fails() {
    let r = common::rig();
    r.doc(true, 365);
    let s = r.sign(1, "dep-a");
    let a =
        r.w.attest("guardian-1", "dep-a", "partner-pass", "NOC-1234")
            .unwrap();
    r.w.verify("staff-1", &a).unwrap();
    r.w.revoke("guardian-1", &s.id, "test").unwrap();
    assert_eq!(r.w.verify_chain().unwrap(), None);
    // Tamper under the store: drop the guard trigger and rewrite the typed name.
    let raw = rusqlite::Connection::open(r.db()).unwrap();
    raw.execute_batch(
        "DROP TRIGGER waivers_signatures_no_update;
         UPDATE waivers_signatures SET typed_name = 'Mallory Nocturne';",
    )
    .unwrap();
    // Seq 2 is the sign row (1 = publish).
    assert_eq!(r.w.verify_chain().unwrap(), Some(2));
}

#[test]
fn ip_and_user_agent_are_salted_hashes_only() {
    let r = common::rig();
    r.doc(true, 365);
    r.sign(1, "dep-a");
    let raw = rusqlite::Connection::open(r.db()).unwrap();
    let (ip, ua): (String, String) = raw
        .query_row("SELECT ip_hash, ua_hash FROM waivers_signatures", [], |x| {
            Ok((x.get(0)?, x.get(1)?))
        })
        .unwrap();
    let dump: String = raw
        .query_row("SELECT group_concat(quote(s.ip_hash)||s.ua_hash||s.sig_path||s.typed_name) FROM waivers_signatures s", [], |x| x.get(0))
        .unwrap();
    assert!(!dump.contains("203.0.113.7") && !dump.contains("NocturneBrowser"));
    assert_eq!(ip.len(), 64);
    assert_ne!(
        ip,
        lilith_plugin_waivers::chain::sha(b"203.0.113.7"),
        "unsalted"
    );
    assert_ne!(ip, ua);
}

#[test]
fn signed_pdf_is_well_formed_and_stored_once() {
    let r = common::rig();
    r.doc(true, 365);
    let s = r.sign(1, "dep-a");
    let v = r.w.current("night-run").unwrap();
    let pdf = r.w.pdf(&s.id).unwrap();
    let key = ObjectKey::parse(&s.pdf_key).unwrap();
    assert_eq!(r.objects.get(&key).unwrap(), pdf);
    let text = String::from_utf8_lossy(&pdf);
    assert!(pdf.starts_with(b"%PDF-1.4\n") && text.ends_with("%%EOF\n"));
    assert!(
        text.contains(&format!("Body sha256: {}", v.sha256)),
        "body hash embedded"
    );
    assert!(text.contains("Ada Nocturne") && text.contains(" l\n"));
    // startxref points at the xref table; every entry points at its object.
    let sx: usize = text
        .rsplit("startxref\n")
        .next()
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(pdf[sx..].starts_with(b"xref\n0 "));
    let table = String::from_utf8(pdf[sx..].to_vec()).unwrap();
    let entries: Vec<&str> = table
        .lines()
        .skip(3)
        .take_while(|l| l.ends_with(" n "))
        .collect();
    assert!(entries.len() >= 5);
    for (i, e) in entries.iter().enumerate() {
        let off: usize = e[..10].parse().unwrap();
        assert!(
            pdf[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()),
            "object {}",
            i + 1
        );
    }
    assert_eq!(lilith_plugin_waivers::chain::sha(&pdf), s.pdf_sha256);
}

#[test]
fn long_text_spans_pages_and_hostile_text_is_escaped() {
    let body = format!("(close) \\ é {}", "Nocturne lantern rules. ".repeat(400));
    let lines = lilith_plugin_waivers::pdf::wrap(&body);
    let pages = lilith_plugin_waivers::pdf::text_pages(&lines);
    assert!(pages.len() > 1);
    assert!(pages[0].starts_with("BT") && pages[0].contains("\\(close\\) \\\\ ?"));
}

#[test]
fn attestation_and_audit_trail() {
    let r = common::rig();
    r.doc(true, 365);
    assert!(r.w.attestation("dep-a", "partner-pass").unwrap().is_none());
    let a =
        r.w.attest("guardian-1", "dep-a", "partner-pass", "NOC-1234")
            .unwrap();
    let got = r.w.attestation("dep-a", "partner-pass").unwrap().unwrap();
    assert_eq!(
        (got.field_value.as_str(), got.verified),
        ("NOC-1234", false)
    );
    r.w.verify("staff-1", &a).unwrap();
    assert!(
        r.w.attestation("dep-a", "partner-pass")
            .unwrap()
            .unwrap()
            .verified
    );
    assert!(r.w.verify("staff-1", &a).is_err());
    let s = r.sign(1, "dep-a");
    r.w.revoke("admin-1", &s.id, "duplicate").unwrap();
    let acts = r.actions();
    for want in [
        "waivers.doc",
        "waivers.publish",
        "waivers.verify",
        "waivers.sign",
        "waivers.revoke",
    ] {
        assert!(
            acts.iter().any(|a| a == want),
            "{want} not audited: {acts:?}"
        );
    }
}
