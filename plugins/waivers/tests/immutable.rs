//! Versions, signatures and the evidence chain refuse UPDATE and DELETE (triggers),
//! even through the unwalled host store.

use crate::common;

fn refused(r: &common::Rig, sql: &str) {
    let out = r.store.write(|c| c.execute(sql, []));
    assert!(out.is_err(), "{sql} was allowed");
}

#[test]
fn versions_signatures_and_chain_are_insert_only() {
    let r = common::rig();
    r.doc(true, 365);
    r.sign(1, "dep-a");
    refused(&r, "UPDATE waivers_versions SET body_md = 'changed'");
    refused(&r, "DELETE FROM waivers_versions WHERE n = 1");
    refused(
        &r,
        "UPDATE waivers_signatures SET typed_name = 'Someone Else'",
    );
    refused(&r, "DELETE FROM waivers_signatures WHERE n = 1");
    refused(&r, "UPDATE waivers_evidence SET hash = 'x'");
    refused(&r, "DELETE FROM waivers_evidence WHERE seq = 1");
    refused(&r, "DELETE FROM waivers_docs WHERE slug = 'night-run'");
    refused(&r, "UPDATE waivers_docs SET slug = 'other'");
}

#[test]
fn one_live_signature_per_version_dependent_signer() {
    let r = common::rig();
    r.doc(true, 365);
    let s = r.sign(1, "dep-a");
    let again = r.w.sign(&common::sign_in(1, "dep-a"));
    assert!(matches!(again, Err(lilith_plugin_waivers::Error::Exists)));
    r.w.revoke("guardian-1", &s.id, "wrong dependent").unwrap();
    r.sign(1, "dep-a");
}

#[test]
fn bad_input_is_refused_before_any_write() {
    let r = common::rig();
    r.doc(true, 365);
    let mut s = common::sign_in(1, "dep-a");
    s.sig_path = "M 0 0 C 1 1 2 2 3 3";
    assert!(r.w.sign(&s).is_err());
    s.sig_path = "<script>";
    assert!(r.w.sign(&s).is_err());
    let mut s = common::sign_in(1, "dep-a");
    s.typed_name = "  ";
    assert!(r.w.sign(&s).is_err());
    assert!(r.w.sign(&common::sign_in(9, "dep-a")).is_err());
    assert!(r.w.create_doc("a", "Bad Slug", "x", true).is_err());
}
