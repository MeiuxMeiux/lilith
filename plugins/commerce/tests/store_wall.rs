//! SECURITY-REVIEW-1 P9: commerce holds a walled `PluginStore`, so a query against a
//! core table (users, member_profiles, sqlite_master) through it is refused and rolls
//! back, while own `commerce_*` tables work and the member email still arrives through
//! the host port.

mod common;

use std::sync::{Arc, Mutex};

use common::{rig, tee, walled};
use lilith_store::{AuditEvent, AuditSink};

fn core_tables(r: &common::Rig) {
    r.store
        .write(|t| {
            t.execute("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT)", ())?;
            t.execute("INSERT INTO users VALUES ('nocturne-ada', 'Ada')", ())?;
            t.execute(
                "CREATE TABLE member_profiles (user_id TEXT PRIMARY KEY, email TEXT)",
                (),
            )?;
            t.execute(
                "INSERT INTO member_profiles VALUES ('nocturne-ada', 'ada@nocturne.example')",
                (),
            )
        })
        .unwrap();
}

fn refused(e: lilith_store::Error) -> String {
    let s = e.to_string();
    assert!(s.contains("plugin wall"), "{s}");
    s
}

#[test]
fn core_reads_and_writes_through_the_handle_are_refused() {
    let r = rig();
    core_tables(&r);
    let h = walled(&r.store);
    for q in [
        "SELECT name FROM users",
        "SELECT email FROM member_profiles",
        "SELECT name FROM sqlite_master",
    ] {
        let e = h.read(|t| t.all::<(String,)>(q, ())).unwrap_err();
        refused(e);
    }
    let e = h
        .write(|t| t.execute("UPDATE users SET name = 'Mallory'", ()))
        .unwrap_err();
    refused(e);
    let name = r
        .store
        .read(|t| t.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
}

#[test]
fn a_refused_statement_rolls_back_the_own_writes_before_it() {
    let r = rig();
    core_tables(&r);
    let h = walled(&r.store);
    let e = h
        .write(|t| {
            t.execute(
                "INSERT INTO commerce_tax_rates (tax_group, region, rate_bps, set_ms)
                 VALUES ('standard', 'ZZ', 1, 0)",
                (),
            )?;
            t.all::<(String,)>("SELECT id FROM users", ())
        })
        .unwrap_err();
    refused(e);
    let q = "SELECT COUNT(*) FROM commerce_tax_rates WHERE region = 'ZZ'";
    assert_eq!(r.store.read(|t| t.one::<(i64,)>(q, ())).unwrap().0, 0);
}

#[test]
fn own_tables_work_and_the_member_email_comes_through_the_port() {
    let r = rig();
    core_tables(&r);
    let (_p, v) = tee(&r, 3);
    assert_eq!(r.shop.level(v).unwrap().on_hand, 3);
    let got = r.shop.profile_email("nocturne-ada").unwrap();
    assert_eq!(got.as_deref(), Some("ada@nocturne.example"));
}

#[test]
fn audited_writes_need_the_host_sink_and_commit_with_it() {
    let r = rig();
    let ev = || AuditEvent {
        actor: "nocturne-admin".into(),
        action: "commerce.test".into(),
        target: "x".into(),
        data: String::new(),
    };
    let e = walled(&r.store)
        .write_audited(|_| Ok(((), Some(ev()))))
        .unwrap_err();
    assert!(e.to_string().contains("no audit sink"), "{e}");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let rec = seen.clone();
    let sink: AuditSink = Arc::new(move |_c, e| {
        rec.lock().unwrap().push(e.clone());
        Ok(())
    });
    let h = walled(&r.store).with_audit(sink);
    h.write_audited(|_| Ok(((), Some(ev())))).unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![ev()]);
}
