//! The tray's plain model: the light (grey, amber, green), the menu rows for a state
//! and the addresses they open. tray_ui.rs draws it; tests cover it without a display.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Wry};

use super::{Phase, Status};

/// Grey = paused or stopped, amber = starting or not answering yet, green = serving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Grey,
    Amber,
    Green,
}

pub fn light(st: &Status, paused: bool, healthy: bool) -> Light {
    match (paused, st.phase, healthy) {
        (true, _, _) | (_, Phase::Stopped, _) => Light::Grey,
        (_, Phase::Up, true) => Light::Green,
        _ => Light::Amber,
    }
}

pub const STATE: &str = "hearth.state";
pub const SITE: &str = "hearth.site";
pub const ADMIN: &str = "hearth.admin";
pub const SETUP: &str = "hearth.setup";
pub const PAUSE: &str = "hearth.pause";
pub const LOGS: &str = "hearth.logs";
pub const QUIT: &str = "hearth.quit";
pub const ROLLBACK: &str = "hearth.rollback";
pub const UPDATE: &str = "hearth.update";

/// One menu row: id, label, enabled.
pub type Row = (&'static str, String, bool);

/// The menu for this state. "Finish setup" shows only while lilithd holds a wizard
/// token (no owner yet); Backups and Updates live in the admin until updates exist.
pub fn rows(st: &Status, paused: bool, healthy: bool) -> Vec<Row> {
    let up = light(st, paused, healthy) == Light::Green;
    let said = match light(st, paused, healthy) {
        Light::Grey => "Lilith is paused",
        Light::Amber => "Lilith is starting",
        Light::Green => "Lilith is running",
    };
    let mut v: Vec<Row> = vec![(STATE, said.into(), false)];
    if st.token.is_some() && !paused {
        v.push((SETUP, "Finish setup".into(), up));
    }
    v.push((SITE, "Open my site".into(), up));
    v.push((ADMIN, "Open admin".into(), up));
    v.push((PAUSE, if paused { "Resume" } else { "Pause" }.into(), true));
    v.push((LOGS, "Logs folder".into(), true));
    v.push((QUIT, "Quit".into(), true));
    v
}

/// HEARTH-09d: "Update to <v>" (only when updates are on and a newer release is
/// installed) and "Roll back to <previous>", inserted above Pause. Both need lilithd
/// stopped for a moment, so neither shows while paused.
pub fn release(mut v: Vec<Row>, previous: Option<&str>, update: Option<&str>) -> Vec<Row> {
    let paused = v.iter().any(|(id, l, _)| *id == PAUSE && l == "Resume");
    let at = v
        .iter()
        .position(|(id, _, _)| *id == PAUSE)
        .unwrap_or(v.len());
    let mut add: Vec<Row> = Vec::new();
    if let Some(u) = update.filter(|_| !paused) {
        add.push((UPDATE, format!("Update to {u}"), true));
    }
    if let Some(p) = previous.filter(|_| !paused) {
        add.push((ROLLBACK, format!("Roll back to {p}"), true));
    }
    v.splice(at..at, add);
    v
}

/// What a menu id opens on lilithd at `port`. `localhost`, not 127.0.0.1: the owner's
/// passkey is bound to the address it was made on (HEARTH-01).
pub fn url(id: &str, port: u16, st: &Status) -> Option<String> {
    let base = format!("http://localhost:{port}");
    match id {
        SITE => Some(format!("{base}/")),
        ADMIN => Some(format!("{base}/admin")),
        SETUP => st
            .token
            .as_ref()
            .map(|t| format!("{base}/admin/hearth#{t}")),
        _ => None,
    }
}

/// Recolours the icon's RGBA in place: grey drops colour, amber tints, green keeps it.
pub fn tint(rgba: &mut [u8], l: Light) {
    for px in rgba.chunks_exact_mut(4) {
        let (r, g, b) = (u32::from(px[0]), u32::from(px[1]), u32::from(px[2]));
        let y = ((r * 299 + g * 587 + b * 114) / 1000) as u8;
        match l {
            Light::Green => {}
            Light::Grey => (px[0], px[1], px[2]) = (y, y, y),
            Light::Amber => (px[0], px[1], px[2]) = (y.max(160), (y / 2).max(100), y / 6),
        }
    }
}

/// True when lilithd answers `GET /health` with 200 on the loopback port.
pub fn healthy(port: u16) -> bool {
    use std::io::{Read, Write};
    let wait = std::time::Duration::from_millis(500);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, wait) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(wait));
    let mut head = [0u8; 12];
    s.write_all(b"GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n")
        .is_ok()
        && s.read_exact(&mut head).is_ok()
        && head.starts_with(b"HTTP/1.")
        && head.ends_with(b" 200")
}

pub fn menu(app: &AppHandle<Wry>, rows: &[Row]) -> tauri::Result<Menu<Wry>> {
    let m = Menu::new(app)?;
    for (id, label, on) in rows {
        m.append(&MenuItem::with_id(app, *id, label, *on, None::<&str>)?)?;
    }
    Ok(m)
}

/// The app icon in this light (no extra art: the brand icon, recoloured).
pub fn icon(l: Light) -> Image<'static> {
    let base = tauri::include_image!("../brand/icons/icon-32.png");
    let mut rgba = base.rgba().to_vec();
    tint(&mut rgba, l);
    Image::new_owned(rgba, base.width(), base.height())
}
