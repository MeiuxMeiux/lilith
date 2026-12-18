//! DOGFOOD-09: the admin shell page's <title> uses the product title (`title = "Nocturne"`),
//! not the id (`name = "nocturne"`); no title (or a blank one) falls back to the id.

use crate::rig;

use rig::{reboot, SHELL_JS};

async fn admin_html(toml: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lilith.toml"), toml).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    let r = reboot(dir);
    let (code, _, html) = r.call("GET", "/admin", None, false, None).await;
    assert_eq!(code, 200, "{html}");
    html
}

#[tokio::test]
async fn a_titled_product_names_the_admin_by_its_title() {
    let toml = "name = \"nocturne\"\ntitle = \"Nocturne\"\ndata_dir = \"data\"\n";
    let html = admin_html(toml).await;
    assert!(html.contains("<title>Nocturne admin</title>"), "{html}");
}

#[tokio::test]
async fn no_title_falls_back_to_the_id() {
    for toml in [
        "name = \"nocturne\"\ndata_dir = \"data\"\n",
        "name = \"nocturne\"\ntitle = \"\"\ndata_dir = \"data\"\n",
    ] {
        let html = admin_html(toml).await;
        assert!(
            html.contains("<title>nocturne admin</title>"),
            "{toml}: {html}"
        );
    }
}
