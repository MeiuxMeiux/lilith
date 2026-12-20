// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use super::*;
use crate::TEST_ID;

fn serving(port: u16, token: &str) -> CoreInfo {
    CoreInfo {
        url: Some(format!("http://127.0.0.1:{port}")),
        token: Some(token.into()),
        error: None,
    }
}

fn failed(error: &str) -> CoreInfo {
    CoreInfo { url: None, token: None, error: Some(error.into()) }
}

fn u(s: &str) -> Url {
    Url::parse(s).unwrap()
}

#[test]
fn the_outcome_compares_cores_start_with_the_plan() {
    let planned = serving(4100, "t");
    assert_eq!(outcome(&planned, &serving(4100, "t")), Outcome::Planned);
    assert_eq!(
        outcome(&planned, &failed("storage locked")),
        Outcome::Failed("storage locked".into())
    );
    assert_eq!(
        outcome(&planned, &serving(4101, "t")),
        Outcome::Moved("http://127.0.0.1:4101".into())
    );
    assert!(matches!(outcome(&planned, &serving(4100, "u")), Outcome::Failed(_)), "another token");
    // No port could be reserved: Core started first and the plan is its own result.
    assert_eq!(outcome(&failed("bind"), &failed("bind")), Outcome::Failed("bind".into()));
}

/// The red for c-core-after-window phase 2: a failed or moved Core turns the planned page away.
#[test]
fn a_failed_or_moved_core_redirects_every_app_page_once() {
    let failed = Some(Outcome::Failed("storage locked".into()));
    let to = redirect_for(&TEST_ID, failed.as_ref(), &u("tauri://localhost/index.html#/library"))
        .expect("turned away");
    assert_eq!(
        to.as_str(),
        "tauri://localhost/index.html?meiux-test-core-error=storage+locked#/library"
    );
    assert_eq!(redirect_for(&TEST_ID, failed.as_ref(), &to), None, "the error page itself loads");
    let moved = Some(Outcome::Moved("http://127.0.0.1:4101".into()));
    let to = redirect_for(&TEST_ID, moved.as_ref(), &u("http://tauri.localhost/index.html"))
        .expect("turned away");
    assert_eq!(
        to.query_pairs().find(|(k, _)| k == TEST_ID.core_url_param).unwrap().1,
        "http://127.0.0.1:4101"
    );
    assert_eq!(redirect_for(&TEST_ID, moved.as_ref(), &to), None);
}

#[test]
fn a_planned_or_unsettled_core_lets_pages_through() {
    let target = u("tauri://localhost/index.html");
    assert_eq!(redirect_for(&TEST_ID, Some(&Outcome::Planned), &target), None);
    assert_eq!(redirect_for(&TEST_ID, None, &target), None);
    let gate = CoreGate::new(&TEST_ID);
    gate.settle(&serving(1, "t"), &serving(1, "t"));
    assert_eq!(gate.redirect(&target), None);
    let gate = CoreGate::new(&TEST_ID);
    gate.settle(&serving(1, "t"), &failed("x"));
    assert!(gate.redirect(&target).is_some());
}

/// Runs the init script in node with a stub window/location/history.
fn run_script(planned: &CoreInfo, search: &str) -> Option<serde_json::Value> {
    let stub = format!(
        "const window = globalThis; let replaced = null; globalThis.location = {{ search: {s}, pathname: '/index.html', hash: '#/x' }}; \
globalThis.history = {{ state: null, replaceState: (_a, _b, url) => {{ replaced = url; }} }};\n{script}\n\
console.log(JSON.stringify({{ info: window.__MEIUX_TEST_CORE__, frozen: Object.isFrozen(window.__MEIUX_TEST_CORE__), replaced }}));",
        s = serde_json::to_string(search).unwrap(),
        script = init_script(&TEST_ID, planned)
    );
    let out = std::process::Command::new("node").arg("-e").arg(stub).output().ok()?;
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    Some(serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn the_init_script_defines_the_plan_or_the_error() {
    let planned = serving(4100, "tok</script>");
    assert!(init_script(&TEST_ID, &planned).contains("\\u003c/script>"), "`<` escaped");
    let Some(ok) = run_script(&planned, "") else {
        return eprintln!("node not found: init script behaviour unchecked here");
    };
    assert_eq!(ok["info"]["url"], "http://127.0.0.1:4100");
    assert_eq!(ok["info"]["token"], "tok</script>");
    assert_eq!(ok["frozen"], true);
    assert_eq!(ok["replaced"], serde_json::Value::Null, "a good start leaves the URL alone");
    let bad = run_script(&planned, "?a=1&meiux-test-core-error=storage+locked").unwrap();
    assert_eq!(
        bad["info"],
        serde_json::json!({ "url": null, "token": null, "error": "storage locked" })
    );
    assert_eq!(bad["frozen"], true);
    assert_eq!(
        bad["replaced"], "/index.html?a=1#/x",
        "the error leaves the URL, other params stay"
    );
}

#[test]
fn the_init_script_follows_a_moved_core_only_on_loopback() {
    let planned = serving(4100, "tok");
    let Some(moved) = run_script(&planned, "?meiux-test-core-url=http%3A%2F%2F127.0.0.1%3A4101")
    else {
        return;
    };
    assert_eq!(
        moved["info"],
        serde_json::json!({ "url": "http://127.0.0.1:4101", "token": "tok", "error": null })
    );
    assert_eq!(moved["replaced"], "/index.html#/x");
    for evil in [
        "https%3A%2F%2Fevil.example",
        "http%3A%2F%2F127.0.0.1%3A1%2Fx",
        "http%3A%2F%2F127.0.0.1.evil%3A80",
    ] {
        let refused = run_script(&planned, &format!("?meiux-test-core-url={evil}")).unwrap();
        assert_eq!(refused["info"]["url"], serde_json::Value::Null, "{evil}");
        assert_eq!(
            refused["info"]["token"],
            serde_json::Value::Null,
            "{evil}: the token never goes elsewhere"
        );
    }
}
