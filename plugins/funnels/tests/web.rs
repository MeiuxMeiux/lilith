//! F8-07 web: no-JS step pages, sticky variants by first-party cookie, the capture POST
//! (bot check, lead, mail opt-in), GPC/DNT counted only in anonymous totals.

use axum::http::{header, StatusCode};

use crate::it_1::web_kit::{get, post, rt, send, site};

fn cookie(res: &axum::http::Response<axum::body::Body>) -> String {
    let c = res
        .headers()
        .get(header::SET_COOKIE)
        .expect("visitor cookie");
    c.to_str().unwrap().split(';').next().unwrap().to_owned()
}

#[test]
fn landing_page_is_plain_html_with_a_sticky_cookie() {
    let s = site();
    rt().block_on(async {
        let (res, html) = send(&s.app, get("/launch", &[])).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert!(html.contains("<h1>Meet Nocturne</h1>") && html.contains("Nocturne &lt;beta&gt;"));
        assert!(html.contains("href=\"/p/funnels/launch/1\""), "{html}");
        assert!(!html.contains("<script") && !html.contains("style="));
        let c = cookie(&res);
        assert!(c.starts_with("__Host-lilith-fv="));
        let set = res.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(set.contains("Secure") && set.contains("HttpOnly"));
        let (_, one) = send(&s.app, get("/launch/1", &[("cookie", &c)])).await;
        for _ in 0..5 {
            let (res, again) = send(&s.app, get("/launch/1", &[("cookie", &c)])).await;
            assert!(res.headers().get(header::SET_COOKIE).is_none());
            assert_eq!(one, again.replace(&tok(&again), &tok(&one)));
        }
    });
}

fn tok(html: &str) -> String {
    html.split("name=\"_t\" value=\"")
        .nth(1)
        .unwrap_or("")
        .split('"')
        .next()
        .unwrap()
        .to_owned()
}

#[test]
fn capture_stores_a_lead_subscribes_and_goes_on() {
    let s = site();
    rt().block_on(async {
        let (res, html) = send(&s.app, get("/launch/1", &[])).await;
        let c = cookie(&res);
        let v = if html.contains("Join A") {
            &s.vars.1
        } else {
            &s.vars.2
        };
        assert!(html.contains("method=\"post\" action=\"/p/funnels/launch/1\""));
        let form = format!("_t=ok&variant={v}&email=Night%40Example.test");
        let (res, _) = send(&s.app, post("/launch/1", &form, &[("cookie", &c)])).await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(res.headers()[header::LOCATION], "/p/funnels/launch/2");
        let f = s.rig.book.funnel_id("launch").unwrap().unwrap();
        let leads = s.rig.book.leads(&f).unwrap();
        assert_eq!(leads.len(), 1);
        assert_eq!(leads[0].masked, "n***@example.test");
        assert_eq!(leads[0].variant.as_deref(), Some(v.as_str()));
        let mail = s.mail.0.lock().unwrap().clone();
        assert_eq!(mail.len(), 1);
        assert_eq!(
            (mail[0].0.as_str(), mail[0].1.as_str()),
            ("launch", "Night@Example.test")
        );
        // The same address again: same answer, no second lead, no second mail.
        let (res, _) = send(&s.app, post("/launch/1", &form, &[])).await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(s.rig.book.leads(&f).unwrap().len(), 1);
        assert_eq!(s.mail.0.lock().unwrap().len(), 1);
        let (_, done) = send(&s.app, get("/launch/2", &[])).await;
        assert!(!done.contains("<form"));
    });
}

#[test]
fn a_bot_gets_the_same_redirect_and_stores_nothing() {
    let s = site();
    rt().block_on(async {
        let form = format!("_t=forged&variant={}&email=bot%40example.test", s.vars.1);
        let (res, _) = send(&s.app, post("/launch/1", &form, &[])).await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let f = s.rig.book.funnel_id("launch").unwrap().unwrap();
        assert!(s.rig.book.leads(&f).unwrap().is_empty());
        assert!(s.mail.0.lock().unwrap().is_empty());
    });
}

#[test]
fn bad_address_shows_the_form_again_and_unknown_is_404() {
    let s = site();
    rt().block_on(async {
        let form = format!("_t=ok&variant={}&email=nope", s.vars.1);
        let (res, html) = send(&s.app, post("/launch/1", &form, &[])).await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        assert!(html.contains("role=\"alert\"") && html.contains("<form"));
        let (res, _) = send(
            &s.app,
            post("/launch/1", "_t=ok&variant=x&email=a%40b.test", &[]),
        )
        .await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        for p in ["/nothing", "/launch/9"] {
            assert_eq!(
                send(&s.app, get(p, &[])).await.0.status(),
                StatusCode::NOT_FOUND
            );
        }
        let (res, _) = send(&s.app, post("/launch/0", "_t=ok", &[])).await;
        assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);
    });
}

#[test]
fn gpc_and_dnt_get_no_cookie_and_count_only_in_totals() {
    let s = site();
    rt().block_on(async {
        for h in [("sec-gpc", "1"), ("dnt", "1")] {
            let (res, _) = send(&s.app, get("/launch", &[h])).await;
            assert_eq!(res.status(), StatusCode::OK);
            assert!(res.headers().get(header::SET_COOKIE).is_none());
        }
        let f = s.rig.book.funnel_id("launch").unwrap().unwrap();
        let st = s.rig.book.stats(&f, 0, i64::MAX).unwrap();
        assert_eq!(st[0].views, 2);
        let named = st[0].variants.iter().find(|t| t.id == s.vars.0).unwrap();
        assert_eq!(named.views, 0);
        let anon = st[0].variants.iter().find(|t| t.id.is_empty()).unwrap();
        assert_eq!(anon.views, 2);
    });
}
