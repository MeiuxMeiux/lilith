//! Test plugins and an in-memory migrator; dependency and gating tests.

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use axum::Router;
use lilith_sdk::{JobHandler, MigrationSrc, Plugin};
use lilith_store::Store;
use tower::ServiceExt;

use super::tests_mem::MemMigrator;
use super::{Error, Plugins};

/// A Nocturne plugin: `id`, its `requires`, one table migration, a route and a job.
pub(super) struct Note {
    pub manifest: &'static str,
    pub sql: Mutex<&'static str>,
    pub kind: &'static str,
}

pub(super) fn note(id: &str, requires: &[&str]) -> Arc<Note> {
    let reqs: Vec<String> = requires.iter().map(|r| format!("{r:?}")).collect();
    let manifest = format!(
        "id = {id:?}\nname = \"Nocturne {id}\"\nversion = \"0.1.0\"\napi = \"1.0\"\n\
         kind = \"feature\"\nrequires = [{}]\ncapabilities = [\"store:own\", \
         \"http:routes\", \"jobs\"]\n[routes]\npublic = [\"GET /hello\"]\n",
        reqs.join(", ")
    );
    let t = id.replace('-', "_");
    let sql = format!("CREATE TABLE IF NOT EXISTS {t}_items (id INTEGER PRIMARY KEY, body TEXT)");
    Arc::new(Note {
        manifest: Box::leak(manifest.into_boxed_str()),
        sql: Mutex::new(Box::leak(sql.into_boxed_str())),
        kind: Box::leak(format!("{id}.digest").into_boxed_str()),
    })
}

impl Plugin for Note {
    fn manifest(&self) -> &'static str {
        self.manifest
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        let sql = *self.sql.lock().unwrap();
        vec![MigrationSrc { version: 1, sql }]
    }
    fn routes(&self) -> Option<Router> {
        Some(Router::new().route("/hello", get(|| async { "hi" })))
    }
    fn jobs(&self) -> Vec<JobHandler> {
        vec![JobHandler::new(self.kind, |_| Ok(()))]
    }
}

pub(super) fn load(plugins: Vec<Arc<dyn Plugin>>) -> Result<(Plugins, Store), Error> {
    let store = Store::memory("plugins").unwrap();
    let m = Box::new(MemMigrator(store.clone()));
    Plugins::load(store.clone(), m, plugins).map(|(p, _)| (p, store))
}

#[test]
fn missing_dependency_names_both_plugins() {
    let err = load(vec![note("nocturne-a", &["nocturne-ghost"])])
        .err()
        .unwrap();
    let Error::MissingDependency { plugin, requires } = &err else {
        panic!("{err}")
    };
    assert_eq!(
        (plugin.as_str(), requires.as_str()),
        ("nocturne-a", "nocturne-ghost")
    );
}

#[test]
fn dependency_cycle_is_rejected_with_its_path() {
    let ps: Vec<Arc<dyn Plugin>> = vec![
        note("nocturne-a", &["nocturne-b"]),
        note("nocturne-b", &["nocturne-c"]),
        note("nocturne-c", &["nocturne-a"]),
    ];
    let err = load(ps).err().unwrap();
    let Error::Cycle(path) = &err else {
        panic!("{err}")
    };
    assert_eq!(
        path,
        &["nocturne-a", "nocturne-b", "nocturne-c", "nocturne-a"]
    );
    assert!(err.to_string().contains("nocturne-a -> nocturne-b"));
}

#[test]
fn dependencies_come_first() {
    let ps: Vec<Arc<dyn Plugin>> =
        vec![note("nocturne-a", &["nocturne-b"]), note("nocturne-b", &[])];
    let (p, _) = load(ps).unwrap();
    assert_eq!(p.ids(), ["nocturne-b", "nocturne-a"]);
}

async fn status(r: &Router, path: &str) -> StatusCode {
    let req = Request::get(path).body(Body::empty()).unwrap();
    r.clone().oneshot(req).await.unwrap().status()
}

#[tokio::test]
async fn disabled_plugin_has_zero_routes_and_zero_jobs() {
    let (p, _) = load(vec![note("nocturne-notes", &[])]).unwrap();
    let r = p.router();
    assert!(!p.is_enabled("nocturne-notes").unwrap());
    assert_eq!(
        status(&r, "/p/nocturne-notes/hello").await,
        StatusCode::NOT_FOUND
    );
    assert!(p.jobs().unwrap().is_empty() && p.events().unwrap().is_empty());
    p.enable("nocturne-notes").unwrap();
    assert_eq!(status(&r, "/p/nocturne-notes/hello").await, StatusCode::OK);
    assert_eq!(p.jobs().unwrap()[0].kind, "nocturne-notes.digest");
    p.disable("nocturne-notes").unwrap();
    assert_eq!(
        status(&r, "/p/nocturne-notes/hello").await,
        StatusCode::NOT_FOUND
    );
    assert!(p.jobs().unwrap().is_empty());
}

#[test]
fn nested_table_prefixes_are_refused_either_order() {
    for ids in [
        ["nocturne", "nocturne-notes"],
        ["nocturne-notes", "nocturne"],
    ] {
        let ps: Vec<Arc<dyn Plugin>> = ids.iter().map(|i| note(i, &[]) as _).collect();
        let err = load(ps).err().unwrap().to_string();
        assert!(err.contains("nests with plugin"), "{err}");
    }
    let ps: Vec<Arc<dyn Plugin>> = vec![note("nocturne-a", &[]), note("nocturne-ab", &[])];
    assert!(load(ps).is_ok(), "nocturne_a_ and nocturne_ab_ do not nest");
}
