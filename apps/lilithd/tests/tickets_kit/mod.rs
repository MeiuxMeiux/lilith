//! W7-05b shared kit (`mod tickets_kit;` beside `mod rig;`): one `ManualClock` as the tickets
//! guard clock, tickets on, strict multipart, bot fields (PoW solved), 1x1 PNG, staff by role.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::Request;
use lilith_auth::rbac;
use lilith_kernel::limits::{solve, ManualClock};
use lilithd::audit::ChainHook;
use serde_json::Value;

use crate::rig::{self, parse, Rig, Who};

/// Past the form's `min_ms` (1.5 s).
pub const HUMAN_MS: u64 = 2_000;
const BOUNDARY: &str = "nocturne-boundary-7f3c";
/// A 1x1 transparent PNG.
pub const PNG: &[u8] = b"\
    \x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\
    \x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\x0a\x49\x44\x41\
    \x54\x78\x9c\x63\x00\x01\x00\x00\x05\x00\x01\x0d\x0a\x2d\xb4\x00\x00\x00\x00\x49\
    \x45\x4e\x44\xae\x42\x60\x82";

/// The binary's clock (installed on first use; every later boot's guard reads it).
pub fn clock() -> &'static ManualClock {
    crate::rig::clocks::tickets()
}

/// A booted product with tickets enabled, and its owner.
pub fn rig() -> (Rig, Who) {
    clock();
    let r = rig::rig();
    r.booted.state.plugins.enable("tickets").unwrap();
    let owner = r.owner();
    (r, owner)
}

/// A signed-in user holding `role`.
pub fn user(r: &Rig, owner: &Who, role: &str) -> Who {
    let st = &r.booted.state;
    let name = format!("Nocturne {role}");
    let id = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, &name, role)
    });
    r.who(id.unwrap())
}

/// The text fields of a valid Nocturne report of `kind`.
pub fn report(kind: &str) -> Vec<(String, Vec<u8>)> {
    let f = [("title", "Nocturne queue forgets order"), ("kind", kind)];
    let f = f.map(|(k, v)| (k.to_string(), v.as_bytes().to_vec()));
    with(f.to_vec(), "body", b"Reorder, reload: order is lost.")
}

/// `parts` plus one more part.
pub fn with(mut parts: Vec<(String, Vec<u8>)>, k: &str, v: &[u8]) -> Vec<(String, Vec<u8>)> {
    parts.push((k.to_string(), v.to_vec()));
    parts
}

/// A `multipart/form-data` body; `shot` parts are files.
pub fn multipart(parts: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in parts {
        out.extend(format!("--{BOUNDARY}\r\n").as_bytes());
        let file = "; filename=\"s.png\"\r\nContent-Type: image/png";
        let disp = format!(
            "form-data; name=\"{name}\"{}",
            if name == "shot" { file } else { "" }
        );
        out.extend(format!("Content-Disposition: {disp}\r\n\r\n").as_bytes());
        out.extend(data);
        out.extend(b"\r\n");
    }
    out.extend(format!("--{BOUNDARY}--\r\n").as_bytes());
    out
}

/// Fresh guard fields with the PoW solved (`_ps` from `_pc`, as the island does).
pub async fn bot_fields(r: &Rig) -> Vec<(String, Vec<u8>)> {
    let mut f = raw_fields(r).await;
    let pc = f.iter().find(|(k, _)| k == "_pc").expect("PoW issued");
    let ps = solve(&String::from_utf8_lossy(&pc.1)).expect("solvable");
    f.push(("_ps".into(), ps.into_bytes()));
    f
}

/// Fresh guard fields from `GET /p/tickets/new` (clock moved past `min_ms`), unsolved.
pub async fn raw_fields(r: &Rig) -> Vec<(String, Vec<u8>)> {
    let (code, _, text) = r.call("GET", "/p/tickets/new", None, false, None).await;
    assert_eq!(code, 200, "{text}");
    clock().advance(HUMAN_MS);
    let f = parse(&text)["fields"].clone();
    let map = f.as_object().expect("fields map");
    assert!(map.contains_key("_t") && map.contains_key("_n"), "{f}");
    let s = |v: &Value| v.as_str().unwrap_or("").as_bytes().to_vec();
    map.iter().map(|(k, v)| (k.clone(), s(v))).collect()
}

/// `POST /p/tickets/new` with `parts`, as `who` (cookie, plus the CSRF header when `csrf`).
pub async fn post(
    r: &Rig,
    who: Option<&Who>,
    csrf: bool,
    parts: &[(String, Vec<u8>)],
) -> (u16, Value) {
    let ct = format!("multipart/form-data; boundary={BOUNDARY}");
    let mut b = Request::post("/p/tickets/new")
        .header("content-type", ct)
        .header("user-agent", "Nocturne-UA/1.0");
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
        if csrf {
            b = b.header("x-csrf-token", &w.issued.csrf);
        }
    }
    // A real client declares its length (and so claims only that much intake budget).
    let body = multipart(parts);
    let req = b.header("content-length", body.len());
    let (code, _, text) = r.send(req.body(Body::from(body)).unwrap()).await;
    let v = serde_json::from_str(&text).unwrap_or(Value::Null);
    (code, v)
}

/// An anonymous report that passes the bot check; returns (status, reply).
pub async fn anon(r: &Rig, parts: Vec<(String, Vec<u8>)>) -> (u16, Value) {
    let mut all = bot_fields(r).await;
    all.extend(parts);
    post(r, None, false, &all).await
}

/// The id of ticket `number`, read through the staff list as `staff`.
pub async fn id_of(r: &Rig, staff: &Who, number: &Value) -> String {
    let url = "/admin/api/tickets";
    let (code, _, text) = r.call("GET", url, Some(staff), false, None).await;
    assert_eq!(code, 200, "{text}");
    let list = parse(&text);
    let mut all = list.as_array().unwrap().iter();
    let t = all.find(|t| &t["number"] == number).expect("ticket listed");
    t["id"].as_str().unwrap().to_string()
}
