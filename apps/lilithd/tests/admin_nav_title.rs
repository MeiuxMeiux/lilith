//! DOGFOOD-15: the admin shell header (`GET /admin/api/nav` -> `product`) shows the product
//! title (`title = "Nocturne"`), not the id; no title (or a blank one) falls back to the id.

use crate::rig;

use rig::{parse, reboot};

async fn nav_product(toml: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lilith.toml"), toml).unwrap();
    let r = reboot(dir);
    let owner = r.owner();
    let (code, _, body) = r
        .call("GET", "/admin/api/nav", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    parse(&body)["product"].as_str().unwrap_or("").to_string()
}

#[tokio::test]
async fn a_titled_product_shows_its_title_in_the_nav() {
    let toml = "name = \"nocturne\"\ntitle = \"Nocturne\"\ndata_dir = \"data\"\n";
    assert_eq!(nav_product(toml).await, "Nocturne");
}

#[tokio::test]
async fn no_title_shows_the_id_in_the_nav() {
    for toml in [
        "name = \"nocturne\"\ndata_dir = \"data\"\n",
        "name = \"nocturne\"\ntitle = \"\"\ndata_dir = \"data\"\n",
    ] {
        assert_eq!(nav_product(toml).await, "nocturne", "{toml}");
    }
}
