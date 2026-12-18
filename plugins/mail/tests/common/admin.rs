//! Admin API test rig: a fake host Gate (CSRF valid iff the header is "good"), callers,
//! and a list with one subscriber in every state.

use lilith_sdk::caps::Ctx;
use mail::admin::{self, Admin, Budget, Call, Gate, Head, Op, Reply, Who};
use mail::hooks::suppress::{suppress, Reason};
use mail::lists::{Lists, Source, Subscribed};
use serde_json::{json, Value};

use super::{Fx, MemSealer, NOW};

pub const BASE: &str = "https://nocturne.example/p/mail";
pub const ALL: &[&str] = &[admin::PERM_VIEW, admin::PERM_SEND, admin::PERM_BROADCAST];

pub struct FakeGate {
    pub who: Who,
    pub perms: Vec<&'static str>,
    pub budget: Budget,
}

impl Gate for FakeGate {
    fn who(&self, head: &Head) -> Who {
        match &self.who {
            Who::User { id, stepped_up, .. } => Who::User {
                id: id.clone(),
                csrf_ok: head.csrf.as_deref() == Some("good"),
                stepped_up: *stepped_up,
            },
            other => other.clone(),
        }
    }
    fn can(&self, _who: &Who, perm: &str) -> bool {
        self.perms.contains(&perm)
    }
    fn budget(&self) -> Budget {
        self.budget
    }
}

/// A signed-in human with `perms`, a $1 cap and nothing spent.
pub fn user(perms: &[&'static str], stepped_up: bool) -> FakeGate {
    FakeGate {
        who: Who::User {
            id: "u-admin".into(),
            csrf_ok: false,
            stepped_up,
        },
        perms: perms.to_vec(),
        budget: Budget {
            cap: 1_000_000,
            spent: 0,
        },
    }
}

pub fn admin_of(s: &MemSealer) -> Admin<'_> {
    Admin::new(s, "hello@nocturne.example", "nocturne.example", BASE)
}

/// Run one call; `csrf` sends the valid token.
pub fn run(fx: &Fx, a: &Admin<'_>, g: &FakeGate, op: Op, csrf: bool, body: Value) -> Reply {
    let head = Head {
        cookie: Some("__Host-session=x".into()),
        csrf: csrf.then(|| "good".into()),
        ..Head::default()
    };
    let body = if body.is_null() {
        Vec::new()
    } else {
        body.to_string().into_bytes()
    };
    let ctx: Ctx<'_, _> = fx.ctx();
    admin::handle(a, &ctx, g, &Call { op, head, body }, NOW)
}

pub fn outbox_count(fx: &Fx) -> i64 {
    let q = "SELECT count(*) FROM mail_outbox";
    fx.store.read(|c| c.all::<(i64,)>(q, [])).unwrap()[0].0
}

/// List "news": confirmed (2), pending, unsubscribed, confirmed-but-suppressed.
pub fn seed(fx: &Fx, s: &MemSealer) {
    let l = Lists::new(s);
    let ctx = fx.ctx();
    l.ensure_list(&ctx, "news", "Nocturne news", NOW).unwrap();
    let sub = |email: &str| match l
        .subscribe(&ctx, "news", email, (Source::Form, None), NOW)
        .unwrap()
    {
        Subscribed::Pending {
            sub_id,
            list_id,
            token,
        } => (sub_id, list_id, token),
        other => panic!("expected pending, got {other:?}"),
    };
    for e in ["a@nocturne.example", "b@nocturne.example"] {
        l.confirm(&ctx, &sub(e).2, None, NOW).unwrap();
    }
    sub("pending@nocturne.example");
    let (sid, lid, tok) = sub("gone@nocturne.example");
    l.confirm(&ctx, &tok, None, NOW).unwrap();
    let signed = l.unsubscribe_token(sid, lid);
    l.unsubscribe(&ctx, &signed, (Source::Link, None), NOW)
        .unwrap();
    l.confirm(&ctx, &sub("bounced@nocturne.example").2, None, NOW)
        .unwrap();
    suppress(
        &ctx,
        s,
        "bounced@nocturne.example",
        Reason::HardBounce,
        None,
        NOW,
    )
    .unwrap();
}

/// A draft broadcast to "news" created through the API.
pub fn draft(fx: &Fx, s: &MemSealer) -> i64 {
    let a = admin_of(s);
    let body = json!({ "list": "news", "subject": "Nocturne notes", "text": "Hello." });
    let r = run(fx, &a, &user(ALL, false), Op::BroadcastCreate, true, body);
    assert_eq!(r.status, 200, "{:?}", r.body);
    r.body["id"].as_i64().unwrap()
}
