//! Random `plugin.toml` text: a valid skeleton, then per-line mutations (missing key,
//! wrong type, hostile or traversal value, very long id, duplicate key, unknown key).
use super::strs::text;
pub use super::tval::{bad_id, q};
use super::tval::{pk, vary, wrong};
use super::Rng;

/// `key = value`, possibly dropped, retyped, hostile, duplicated, or joined by an unknown key.
#[rustfmt::skip]
fn line(r: &mut Rng, out: &mut String, rate: usize, key: &str, good: impl FnOnce(&mut Rng) -> String) {
    let v = match r.below(rate) {
        0 => return,
        1 => wrong(r),
        2 => q(&bad_id(r)),
        _ => good(r),
    };
    out.push_str(&format!("{key} = {v}\n"));
    if r.one_in(rate * 6) {
        out.push_str(&format!("{key} = {}\n", q("dup")));
    }
    if r.one_in(rate * 6) {
        out.push_str(&format!("{} = 1\n", q(&bad_id(r))));
    }
}

fn arr(r: &mut Rng, rate: usize, good: &[&str]) -> String {
    let n = r.below(4);
    let items: Vec<String> = (0..n)
        .map(|_| {
            q(&if r.one_in(rate) {
                bad_id(r)
            } else {
                r.pick(good).to_string()
            })
        })
        .collect();
    format!("[{}]", items.join(", "))
}

/// One manifest text. Plugin id is `nocturne-chat` unless mutated. One in three is
/// hostile (most lines mutated); the rest are valid but for a rare mutation.
pub fn manifest(r: &mut Rng) -> String {
    let (mut o, rate) = (String::new(), if r.one_in(3) { 5 } else { 300 });
    let w = |r: &mut Rng, good: &str| if rate < 9 { text(r) } else { good.into() };
    line(r, &mut o, rate, "id", |_| q("nocturne-chat"));
    line(r, &mut o, rate, "name", |r| q(&w(r, "Chat")));
    line(r, &mut o, rate, "version", |_| q("0.1.0"));
    let good = pk(r, &["1.0", "1.0", "1.3"]);
    let api = vary(r, rate, good, &["1.0", "2.0", "0.9", "1", "1.x", "01.0"]);
    line(r, &mut o, rate, "api", |_| q(api));
    let kind = pk(r, &["feature", "integration", "devtools", "theme"]);
    line(r, &mut o, rate, "kind", |_| q(kind));
    line(r, &mut o, rate, "requires", |r| {
        arr(r, rate, &["mail", "content"])
    });
    let caps = |r: &mut Rng| arr(r, rate, &["store:own", "mail:send", "jobs"]);
    line(r, &mut o, rate, "capabilities", |r| {
        if rate < 9 {
            caps(r)
        } else {
            "[\"mail:send\"]".into()
        }
    });
    line(r, &mut o, rate, "secrets", |r| {
        arr(r, rate, &["chat_token"])
    });
    line(r, &mut o, rate, "settings", |r| {
        q(pk(
            r,
            &["settings.schema.json", "../x.json", "/etc/x", "a\0"],
        ))
    });
    if r.one_in(2) {
        o.push_str("[egress]\n");
        let cap = vary(r, rate, "mail:send", &["mail:send", "jobs", "net:any"]);
        line(r, &mut o, rate, &q(cap), |r| {
            arr(r, rate, &["api.mail.example"])
        });
    }
    if r.one_in(3) {
        o.push_str("[budget]\n");
        line(r, &mut o, rate, "unit", |_| q("usd"));
        line(r, &mut o, rate, "default_cap", |r| {
            vary(r, rate, "0", &["0", "5"]).into()
        });
    }
    let perms = [
        "nocturne_chat.post",
        "nocturne_chat.mod.ban",
        "nocturne_chat.read",
    ];
    for i in 0..r.below(4) {
        o.push_str("[[permissions]]\n");
        line(r, &mut o, rate, "id", |r| {
            q(vary(r, rate, perms[i % 3], &perms))
        });
        line(r, &mut o, rate, "default_roles", |r| {
            arr(r, rate, &["admin", "member"])
        });
    }
    let navs = ["rooms", "bans", "logs"];
    let n = r.below(4);
    for i in 0..n {
        o.push_str("[[nav]]\n");
        line(r, &mut o, rate, "id", |r| {
            q(vary(r, rate, navs[i % 3], &navs))
        });
        line(r, &mut o, rate, "label", |r| q(&w(r, "Rooms")));
        if r.one_in(2) {
            line(r, &mut o, rate, "space", |r| {
                q(vary(r, rate, "chat", &["home", "chat", "nope"]))
            });
        }
    }
    if r.one_in(2) {
        o.push_str("[[space]]\n");
        line(r, &mut o, rate, "id", |_| q("chat"));
        line(r, &mut o, rate, "label", |_| q("Chat"));
        if n > 0 && r.one_in(2) {
            line(r, &mut o, rate, "landing", |r| {
                q(vary(r, rate, "rooms", &navs))
            });
        }
        line(r, &mut o, rate, "home_for", |r| {
            arr(r, rate, &["moderator"])
        });
    }
    if r.one_in(4) {
        o.push_str("[extra]\n");
        o.push_str(&format!("{} = {}\n", q(&bad_id(r)), q(&text(r))));
    }
    o
}
