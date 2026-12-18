//! Notify test helpers: the mail Fx plus migration 0008, and Nocturne recipients.
//! Until `pub mod notify;` + 0008 are registered in src/lib.rs, each notify test root
//! compiles the module via `#[path]` and applies 0008 here (both idempotent after).
#![allow(dead_code)]

use crate::common::Fx;
use mail::notify::{Recipient, Role};

const NOTIFY_SQL: &str = include_str!("../../migrations/0008_notify.sql");

/// Fx with the notify tables (one statement per `;`-terminated line group).
pub fn fx() -> Fx {
    let fx = Fx::new();
    let mut cur = String::new();
    for line in NOTIFY_SQL
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
    {
        cur.push_str(line);
        cur.push('\n');
        if line.trim_end().ends_with(';') {
            let stmt = std::mem::take(&mut cur);
            fx.store.write(|c| c.execute(&stmt, [])).unwrap();
        }
    }
    fx
}

pub fn who(user: &str, role: Role, affected: bool) -> Recipient {
    Recipient {
        user: user.into(),
        role,
        email: format!("{user}@nocturne.example"),
        affected,
    }
}

/// (status, last_error) of every outbox row, in id order.
pub fn outbox(fx: &Fx) -> Vec<(String, Option<String>)> {
    fx.store
        .read(|c| c.all("SELECT status, last_error FROM mail_outbox ORDER BY id", []))
        .unwrap()
}

/// (idem_key, skipped) of every notify log row, in id order.
pub fn log(fx: &Fx) -> Vec<(String, Option<String>)> {
    fx.store
        .read(|c| {
            c.all(
                "SELECT idem_key, skipped FROM mail_notify_log ORDER BY id",
                [],
            )
        })
        .unwrap()
}

pub const FROM: &str = "bookings@nocturne.example";
