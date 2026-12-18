//! DOGFOOD-10: explicit local dev boot. A product with a domain boots with rp id + setup
//! link on http://localhost:<port> only via `boot_local_dev` on a loopback listen; any other
//! bind is a typed refusal; plain `boot` keeps https://<domain>; cookies are unchanged.

use crate::rig;

use lilithd::boot::{boot_local_dev, NotLoopback};
use lilithd::{app, boot, ui, Booted};
use rig::{opts, parse, Rig};

const DOMAIN_TOML: &str =
    "name = \"Nocturne\"\nslug = \"nocturne\"\ndata_dir = \"data\"\ndomain = \"nocturne.example\"\n";

fn product(toml: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lilith.toml"), toml).unwrap();
    dir
}

fn rig_with(dir: tempfile::TempDir, booted: Booted) -> Rig {
    let assets = ui::Assets::load(&opts(dir.path()).ui_dist).unwrap();
    let app = app(&booted, assets);
    Rig { dir, booted, app }
}

/// The rp id the setup ceremony hands the browser for `link`.
async fn rp_id(r: &Rig, link: &str) -> String {
    let token = link.split('#').nth(1).unwrap();
    let body = format!(r#"{{"token":"{token}","name":"Nocturne Owner"}}"#);
    let path = "/admin/api/setup/begin";
    let (code, _, text) = r.call("POST", path, None, false, Some(&body)).await;
    assert_eq!(code, 200, "{text}");
    parse(&text)["options"]["publicKey"]["rp"]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn dev_mode_on_loopback_uses_localhost_for_link_and_rp_id() {
    let dir = product(DOMAIN_TOML);
    let mut o = opts(dir.path());
    o.listen = "127.0.0.1:8899".into();
    let b = boot_local_dev(&o, Vec::new()).unwrap();
    let link = b.setup_link.clone().expect("empty install gets a link");
    assert!(
        link.starts_with("http://localhost:8899/admin/setup#"),
        "{link}"
    );
    assert_eq!(b.state.origin, "http://localhost:8899");
    let r = rig_with(dir, b);
    assert_eq!(rp_id(&r, &link).await, "localhost");
}

#[test]
fn dev_mode_refuses_any_non_loopback_bind_and_creates_no_data() {
    for listen in [
        "0.0.0.0:8787",
        "[::]:8787",
        "192.168.1.5:8787",
        "localhost:8787",
        "8787",
    ] {
        let dir = product(DOMAIN_TOML);
        let mut o = opts(dir.path());
        o.listen = listen.into();
        let want = NotLoopback(listen.into());
        assert_eq!(NotLoopback::check(listen), Err(want.clone()), "{listen}");
        let e = boot_local_dev(&o, Vec::new()).expect_err(listen);
        assert_eq!(e, want.to_string());
        assert!(
            !dir.path().join("data").exists(),
            "{listen}: refused before boot"
        );
    }
    assert_eq!(NotLoopback::check("[::1]:8787"), Ok(()));
}

#[tokio::test]
async fn default_boot_keeps_the_configured_domain() {
    let dir = product(DOMAIN_TOML);
    let b = boot(&opts(dir.path()), Vec::new()).unwrap();
    let link = b.setup_link.clone().unwrap();
    assert!(
        link.starts_with("https://nocturne.example/admin/setup#"),
        "{link}"
    );
    assert_eq!(b.state.origin, "https://nocturne.example");
    let r = rig_with(dir, b);
    assert_eq!(rp_id(&r, &link).await, "nocturne.example");
}

#[test]
fn dev_session_cookie_is_the_beta_up_cookie() {
    // beta-up = plain boot, no domain, loopback; dev mode must issue the same cookie shape.
    let (b, d) = (product(rig::TOML), product(DOMAIN_TOML));
    let (bo, dop) = (opts(b.path()), opts(d.path()));
    let beta = rig_with(b, boot(&bo, Vec::new()).unwrap());
    let dev = rig_with(d, boot_local_dev(&dop, Vec::new()).unwrap());
    let shape = |r: &Rig| {
        let c = r.owner().issued.cookie;
        let (name, rest) = c.split_once('=').unwrap();
        let attrs = rest.split_once(';').unwrap().1.to_string();
        assert!(
            attrs.contains("Secure") && attrs.contains("HttpOnly"),
            "{c}"
        );
        (name.to_string(), attrs)
    };
    let d = shape(&dev);
    assert_eq!(d.0, "__Host-lilith_session");
    assert_eq!(d, shape(&beta));
}
