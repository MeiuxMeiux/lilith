//! DD-16 staff roles: seeded custom roles; supervisor/helper grants scoped to one run
//! (RBAC v3 subtree) and dead after the run day.

use std::time::{SystemTime, UNIX_EPOCH};

use lilith_auth::magic::run_roles::{grant_for_run, on_run, seed_roles};
use lilith_auth::rbac::{self, AuditHook, Decision, Event, PermDecl, Reason};
use lilith_store::{migrate, Conn, Store, Ulid};

const DAY: i64 = 24 * 60 * 60 * 1000;
const TABLE: &[(&str, &[&str])] = &[
    ("dispatcher", &["crew.view", "crew.manage"]),
    ("supervisor", &["crew.view", "crew.checkin"]),
    ("helper", &["crew.view"]),
];
struct NoAudit;
impl AuditHook for NoAudit {
    fn record(&self, _c: &Conn<'_>, _e: &Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

fn decl(id: &str) -> PermDecl {
    PermDecl {
        id: id.into(),
        default_roles: vec![],
    }
}

fn rig() -> (tempfile::TempDir, Store, Ulid, Ulid) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    migrate::run(&path, &rbac::migrations().unwrap()).unwrap();
    let store = Store::open(&path).unwrap();
    let (o, m) = rbac::in_tx(&store, |c| {
        rbac::register_plugin(c, "crew", &[decl("crew.view"), decl("crew.manage")])?;
        let o = rbac::create_first_owner(c, &NoAudit, "Nocturne Owner")?;
        Ok((
            o,
            rbac::create_user(c, &NoAudit, o, "Nocturne Staff", "member")?,
        ))
    })
    .unwrap();
    (dir, store, o, m)
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn on(s: &Store, u: Ulid, perm: &str, run: &str) -> Decision {
    s.read(|c| Ok(on_run(c, u, perm, run))).unwrap().unwrap()
}

#[test]
fn seed_is_idempotent_and_picks_up_late_permissions() {
    let (_d, s, o, _m) = rig();
    let skipped = rbac::in_tx(&s, |c| seed_roles(c, &NoAudit, o, TABLE)).unwrap();
    assert_eq!(skipped, vec!["supervisor:crew.checkin".to_string()]);
    let again = rbac::in_tx(&s, |c| seed_roles(c, &NoAudit, o, TABLE)).unwrap();
    assert_eq!(again, skipped, "second seed changes nothing");
    rbac::in_tx(&s, |c| {
        rbac::register_plugin(c, "crew", &[decl("crew.view"), decl("crew.checkin")])
    })
    .unwrap();
    assert!(rbac::in_tx(&s, |c| seed_roles(c, &NoAudit, o, TABLE))
        .unwrap()
        .is_empty());
    let roles = s.read(|c| Ok(rbac::roles(c))).unwrap().unwrap();
    let perms = |n: &str| roles.iter().find(|r| r.0 == n).unwrap().1.clone();
    assert_eq!(perms("supervisor"), vec!["crew.checkin", "crew.view"]);
    assert_eq!(perms("dispatcher"), vec!["crew.manage", "crew.view"]);
    assert_eq!(perms("helper"), vec!["crew.view"]);
}

#[test]
fn run_grant_allows_its_run_only() {
    let (_d, s, o, m) = rig();
    rbac::in_tx(&s, |c| {
        seed_roles(c, &NoAudit, o, TABLE)?;
        grant_for_run(c, &NoAudit, o, m, "supervisor", "run-a", now() + DAY)
    })
    .unwrap();
    assert_eq!(on(&s, m, "crew.view", "run-a"), Decision::Allow);
    assert_eq!(
        on(&s, m, "crew.view", "run-b"),
        Decision::Deny(Reason::OutOfScope)
    );
    assert_eq!(
        on(&s, m, "crew.manage", "run-a"),
        Decision::Deny(Reason::NoGrant)
    );
    let global = s
        .read(|c| Ok(rbac::can(c, m, "crew.view")))
        .unwrap()
        .unwrap();
    assert!(!global, "a run grant never reaches global checks");
}

#[test]
fn run_grant_is_dead_the_next_day() {
    let (_d, s, o, m) = rig();
    let (yesterday_end, today_end) = (now() - 1, now() + DAY);
    rbac::in_tx(&s, |c| {
        seed_roles(c, &NoAudit, o, TABLE)?;
        grant_for_run(c, &NoAudit, o, m, "helper", "run-old", yesterday_end)?;
        grant_for_run(c, &NoAudit, o, m, "helper", "run-new", today_end)
    })
    .unwrap();
    assert_eq!(
        on(&s, m, "crew.view", "run-old"),
        Decision::Deny(Reason::Expired)
    );
    assert_eq!(on(&s, m, "crew.view", "run-new"), Decision::Allow);
}

#[test]
fn run_grants_need_assign_and_scope() {
    let (_d, s, o, m) = rig();
    rbac::in_tx(&s, |c| seed_roles(c, &NoAudit, o, TABLE)).unwrap();
    let e = rbac::in_tx(&s, |c| {
        grant_for_run(c, &NoAudit, m, m, "helper", "r", now())
    });
    assert!(
        matches!(e, Err(rbac::Error::Forbidden(_))),
        "a member cannot self-grant"
    );
}
