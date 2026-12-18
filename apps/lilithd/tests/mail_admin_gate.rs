#![cfg(feature = "mail")]
//! W1-06c: the mail admin HostGate resolves the lilith-auth session and enforces step-up
//! on an over-cap broadcast. Over the $0 default cap: no step-up -> 401 step_up_required;
//! with a fresh step-up -> 403 cap_exceeded. A bearer with no session cookie is Nobody.

use crate::rig;

use lilith_plugin_mail::admin::{self, Admin, Call, Gate, Head, Op, Who, PERM_BROADCAST};
use lilith_plugin_mail::lists::{Lists, Source, Subscribed, VaultSealer};
use lilithd::wire::mail_gate::HostGate;
use lilithd::wire::now_ms;
use rig::{rig, Rig};

fn gate(r: &Rig) -> HostGate {
    let st = &r.booted.state;
    HostGate::new(st.sessions.clone(), st.store.clone(), st.ledger.clone())
}

fn head(w: &rig::Who) -> Head {
    Head {
        cookie: Some(w.cookie()),
        bearer: None,
        csrf: Some(w.issued.csrf.clone()),
    }
}

/// Run one admin op through `admin::handle` with the host gate (fresh scoped ctx + sealer).
fn run(r: &Rig, g: &HostGate, head: Head, op: Op) -> admin::Reply {
    let (plugins, host) = r.booted.wiring.get().unwrap();
    let scoped = plugins.scoped("mail", host).unwrap();
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).unwrap();
    let a = Admin::new(
        &sealer,
        "no-reply@nocturne.example",
        "nocturne.example",
        "https://nocturne.example/p/mail",
    );
    admin::handle(
        &a,
        &ctx,
        g,
        &Call {
            op,
            head,
            body: Vec::new(),
        },
        now_ms(),
    )
}

/// A confirmed subscriber on list "news" and a draft broadcast; returns the broadcast id.
fn seed_draft(r: &Rig) -> i64 {
    let (plugins, host) = r.booted.wiring.get().unwrap();
    let scoped = plugins.scoped("mail", host).unwrap();
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).unwrap();
    let l = Lists::new(&sealer);
    let now = now_ms();
    l.ensure_list(&ctx, "news", "Nocturne news", now).unwrap();
    let token = match l
        .subscribe(
            &ctx,
            "news",
            "reader@nocturne.example",
            (Source::Form, None),
            now,
        )
        .unwrap()
    {
        Subscribed::Pending { token, .. } => token,
        other => panic!("{other:?}"),
    };
    l.confirm(&ctx, &token, None, now).unwrap();
    ctx.execute(
        "INSERT INTO mail_broadcasts (list_slug, subject, text_body, status, created_by,
            created_ms, updated_ms) VALUES ('news', 'Hello', 'Hi there', 'draft', 'owner', ?1, ?1)",
        &[&now],
    )
    .unwrap();
    let rows: Vec<(i64,)> = ctx.all("SELECT max(id) FROM mail_broadcasts", &[]).unwrap();
    rows[0].0
}

#[test]
fn who_resolves_session_rbac_and_rejects_bearers() {
    let r = rig();
    r.booted.state.plugins.enable("mail").unwrap();
    let owner = r.owner();
    let g = gate(&r);
    match g.who(&head(&owner)) {
        Who::User {
            id,
            csrf_ok,
            stepped_up,
        } => {
            assert_eq!(id, owner.user.to_string());
            assert!(csrf_ok, "the presented CSRF matches the session");
            assert!(!stepped_up, "no step-up yet");
        }
        other => panic!("{other:?}"),
    }
    // Owner holds mail.broadcast via the `*` role; the gate reads RBAC live.
    let u = Who::User {
        id: owner.user.to_string(),
        csrf_ok: true,
        stepped_up: false,
    };
    assert!(g.can(&u, PERM_BROADCAST));
    // A bare bearer (no session cookie) is Nobody: agents hold no mail scope.
    let bearer = Head {
        cookie: None,
        bearer: Some("agt_whatever".into()),
        csrf: None,
    };
    assert_eq!(g.who(&bearer), Who::Nobody);
    // A fresh step-up is reported through the gate.
    let up = r.step_up(&owner);
    assert!(matches!(
        g.who(&head(&up)),
        Who::User {
            stepped_up: true,
            ..
        }
    ));
}

#[test]
fn an_over_cap_broadcast_demands_step_up() {
    let r = rig();
    r.booted.state.plugins.enable("mail").unwrap();
    let owner = r.owner();
    let g = gate(&r);
    let id = seed_draft(&r);
    // $0 default cap, one recipient -> over cap. No step-up: 401 step_up_required.
    let r1 = run(&r, &g, head(&owner), Op::BroadcastSend(id));
    assert_eq!(r1.status, 401, "{:?}", r1.body);
    assert!(r1.wants_step_up());
    // With a fresh step-up: 403 cap_exceeded (the gate's stepped_up reached broadcast::send).
    let up = r.step_up(&owner);
    let r2 = run(&r, &g, head(&up), Op::BroadcastSend(id));
    assert_eq!(r2.status, 403, "{:?}", r2.body);
    assert_eq!(r2.body["error"], "cap_exceeded");
}
