//! UI review 12-15 #14: the admin page names the product before sign-in, in a standard
//! `<meta name="application-name">` the sign-in card reads (no inline script or style).

use crate::rig;

use rig::rig;

#[tokio::test]
async fn admin_page_carries_the_product_name_meta() {
    let r = rig();
    for path in ["/admin", "/admin/recover"] {
        let (code, _, html) = r.call("GET", path, None, false, None).await;
        assert_eq!(code, 200, "{path}");
        assert!(
            html.contains("<title>Nocturne admin</title><meta name=\"application-name\" content=\"Nocturne\">"),
            "{path}: {html}"
        );
        assert!(!html.contains("style="), "{path}");
    }
}
