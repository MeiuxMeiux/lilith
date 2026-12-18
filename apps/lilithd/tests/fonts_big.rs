//! W1-32 + kernel body limits: per-route upload limits apply above the 1 MiB default.

mod fonts_form;
use crate::rig;

use fonts_form::{form, post, woff2_of};
use rig::rig;

/// The kernel ceiling admits a route's raised limit: a 3 MiB font uploads, while other
/// routes keep the 1 MiB default and anything over the route's own limit is 413.
#[tokio::test]
async fn uploads_over_one_mib_reach_the_route_limit() {
    let r = rig();
    let o = r.step_up(&r.owner());
    let big = woff2_of(3 * 1024 * 1024);
    let (code, body) = post(&r, &o, true, form("Nocturne Big", "OFL", &big)).await;
    assert_eq!(code, 200, "{body}");
    let huge = woff2_of(lilithd::fonts::BODY_LIMIT + 1);
    assert_eq!(
        post(&r, &o, true, form("Nocturne Big", "OFL", &huge))
            .await
            .0,
        413
    );
    let json = format!("{{\"enabled\":true,\"pad\":\"{}\"}}", "x".repeat(1_100_000));
    let up = r.step_up(&o);
    let (code, _, _) = r
        .call(
            "PUT",
            "/admin/api/plugins/content",
            Some(&up),
            true,
            Some(&json),
        )
        .await;
    assert_eq!(code, 413, "JSON routes keep the 1 MiB default");
}
