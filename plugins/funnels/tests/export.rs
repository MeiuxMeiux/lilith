//! NIGHT-LILITH-08 lead export: 401 signed out, 403 without `funnels.leads`, 401
//! `step_up_required` without a fresh step-up, CSV defused, one address-free audit row.

use axum::http::{header, StatusCode};
use lilith_plugin_funnels::web::export::{cell, day};

use crate::it_1::web_kit::{get, rt, send, site, Site};

const PATH: &str = "/admin/launch/leads/export";
const CONSENT: &str = "Nocturne may mail me, \"rarely\".";

fn seeded() -> Site {
    let s = site();
    let (f, _) = s.rig.book.funnel("launch").unwrap().unwrap();
    for e in ["=cmd@x.test", "night@example.test"] {
        s.rig
            .book
            .add_lead(&f, Some(&s.vars.1), e, CONSENT)
            .unwrap();
    }
    s
}

fn exports(s: &Site) -> usize {
    let log = s.rig.audit.lock().unwrap();
    log.iter()
        .filter(|l| l.contains("funnels.leads.export"))
        .count()
}

#[test]
fn signed_out_is_401() {
    let s = seeded();
    let (res, body) = rt().block_on(send(&s.app, get(PATH, &[("x-step", "1")])));
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED, "{body}");
    assert!(body.contains("sign_in") && !body.contains("@"), "{body}");
}

#[test]
fn member_is_403() {
    let s = seeded();
    let head = [("x-who", "nocturne-member"), ("x-step", "1")];
    let (res, body) = rt().block_on(send(&s.app, get(PATH, &head)));
    assert_eq!(res.status(), StatusCode::FORBIDDEN, "{body}");
    assert!(!body.contains("@") && exports(&s) == 0, "{body}");
}

#[test]
fn export_without_step_up_is_401() {
    let s = seeded();
    let (res, body) = rt().block_on(send(&s.app, get(PATH, &[("x-who", "admin")])));
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED, "{body}");
    assert!(body.contains("step_up_required"), "{body}");
    let hint = res.headers().get(header::WWW_AUTHENTICATE).unwrap();
    assert_eq!(hint, "StepUp max_age=300");
    assert!(!body.contains("@") && exports(&s) == 0, "{body}");
}

#[test]
fn stepped_up_admin_gets_defused_csv_and_one_audit_row() {
    let s = seeded();
    let head = [("x-who", "admin"), ("x-step", "1")];
    let (res, body) = rt().block_on(send(&s.app, get(PATH, &head)));
    assert_eq!(res.status(), StatusCode::OK, "{body}");
    let h = res.headers();
    assert!(h[header::CONTENT_TYPE]
        .to_str()
        .unwrap()
        .starts_with("text/csv"));
    assert_eq!(h[header::CACHE_CONTROL], "no-store");
    let disp = h[header::CONTENT_DISPOSITION].to_str().unwrap();
    assert_eq!(disp, "attachment; filename=\"launch-leads.csv\"");
    let lines: Vec<&str> = body.split("\r\n").collect();
    assert_eq!(lines[0], "address,status,consent,day");
    let quoted = "\"Nocturne may mail me, \"\"rarely\"\".\"";
    assert_eq!(
        lines[1],
        format!("\"'=cmd@x.test\",\"new\",{quoted},\"2026-03-14\"")
    );
    assert!(
        lines[2].starts_with("\"night@example.test\",\"new\""),
        "{body}"
    );
    assert_eq!((lines.len(), lines[3]), (4, ""));
    let log = s.rig.audit.lock().unwrap().join("\n");
    let row: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("funnels.leads.export"))
        .collect();
    assert_eq!(row.len(), 1, "{log}");
    assert!(row[0].starts_with("admin funnels.leads.export "), "{log}");
    assert!(row[0].contains("\"funnel\":\"launch\"") && row[0].contains("\"rows\":2"));
    assert!(
        !row[0].contains("example.test") && !row[0].contains("x.test"),
        "{log}"
    );
}

#[test]
fn unknown_funnel_is_404_and_unaudited() {
    let s = seeded();
    let head = [("x-who", "admin"), ("x-step", "1")];
    let (res, _) = rt().block_on(send(&s.app, get("/admin/nope/leads/export", &head)));
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert_eq!(exports(&s), 0);
}

#[test]
fn cells_and_days() {
    for (v, want) in [
        ("+1", "\"'+1\""),
        ("-2", "\"'-2\""),
        ("@a", "\"'@a\""),
        ("ok", "\"ok\""),
    ] {
        assert_eq!(cell(v), want);
    }
    assert_eq!(cell("\tx"), "\"'\tx\"");
    assert_eq!(
        (day(0), day(1_766_016_000_000)),
        ("1970-01-01".into(), "2025-12-18".into())
    );
}
