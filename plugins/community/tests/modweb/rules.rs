//! Hold rules: a moderator reads them (200 no-store), only the admin perm writes (204),
//! out-of-range values are 422 and change nothing.

use axum::http::StatusCode;
use serde_json::{json, Value};

use super::common::moderation::MO;
use super::{call, setup, BOSS};

#[test]
fn rules_read_by_moderators_written_by_admin() {
    let (_r, p, _) = setup("modweb-rules");
    let g = call(&p, "GET", "/mod/rules", Some(MO), false, &Value::Null);
    assert_eq!((g.code, g.cache.as_str()), (StatusCode::OK, "no-store"));
    let was = json!({ "new_days": 3, "links": true, "max_mentions": 5 });
    assert_eq!(g.body, was, "defaults");
    let set = json!({ "new_days": 0, "links": false, "max_mentions": 9 });
    let o = call(&p, "PUT", "/mod/rules", Some(BOSS), true, &set);
    assert_eq!(o.code, StatusCode::NO_CONTENT);
    let g = call(&p, "GET", "/mod/rules", Some(MO), false, &Value::Null);
    assert_eq!(g.body, set);
    let wild = json!({ "new_days": 999, "links": false, "max_mentions": 9 });
    let o = call(&p, "PUT", "/mod/rules", Some(BOSS), true, &wild);
    assert_eq!(o.code, StatusCode::UNPROCESSABLE_ENTITY);
    let half = json!({ "links": false });
    let o = call(&p, "PUT", "/mod/rules", Some(BOSS), true, &half);
    assert_eq!(o.code, StatusCode::UNPROCESSABLE_ENTITY);
    let g = call(&p, "GET", "/mod/rules", Some(MO), false, &Value::Null);
    assert_eq!(g.body, set, "refused writes changed nothing");
}
