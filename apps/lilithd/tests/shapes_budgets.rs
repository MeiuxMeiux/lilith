//! li-budget-panel shape: GET month+scopes, PUT lower 200, raise 401 StepUp, no CSRF 403.

use crate::rig;

use rig::{parse, rig};

#[tokio::test]
async fn budgets_shape_lower_raise_and_csrf() {
    let r = rig();
    let o = r.owner();
    let (code, _, body) = r
        .call("GET", "/admin/api/budgets", Some(&o), false, None)
        .await;
    assert_eq!(code, 200);
    let v = parse(&body);
    let month = v["month"].as_str().unwrap();
    assert_eq!((month.len(), &month[4..5]), (7, "-"));
    let rows = v["scopes"].as_array().unwrap();
    let mail = rows
        .iter()
        .find(|x| x["scope"] == "nocturne.mail")
        .expect("config scope");
    assert_eq!(
        (mail["provider"].as_str(), mail["cap_micros"].as_u64()),
        (Some("mail"), Some(0))
    );
    assert_eq!(mail["spent_micros"], 0);
    let url = "/admin/api/budgets/nocturne.mail";
    let raise = Some(r#"{"period":"month","cap_micros":5000000}"#);
    let (code, _, body) = r.call("PUT", url, Some(&o), false, raise).await;
    assert_eq!((code, parse(&body)["error"].as_str()), (403, Some("csrf")));
    let (code, res, body) = r.call("PUT", url, Some(&o), true, raise).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (401, Some("step_up_required"))
    );
    assert!(res.headers()["www-authenticate"]
        .to_str()
        .unwrap()
        .starts_with("StepUp"));
    let (code, _, body) = r
        .call(
            "PUT",
            url,
            Some(&o),
            true,
            Some(r#"{"period":"month","cap_micros":0}"#),
        )
        .await;
    assert_eq!(code, 200, "{body}");
    let row = parse(&body);
    assert_eq!(
        (row["scope"].as_str(), row["cap_micros"].as_u64()),
        (Some("nocturne.mail"), Some(0))
    );
    assert!(row["provider"].is_string() && row["spent_micros"].is_u64());
    let e = r.editor(&o);
    let (code, _, _) = r
        .call("GET", "/admin/api/budgets", Some(&e), false, None)
        .await;
    assert_eq!(code, 403, "editor lacks settings.edit");
}
