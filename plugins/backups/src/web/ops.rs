//! Run and drill bodies (blocking; `routes.rs` hands them to `spawn_blocking`).

use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::Response;
use serde_json::{json, Value};

use super::gate::{json as reply, refuse};
use super::{BackupsWeb, DRILL_ACTION, RUN_ACTION};
use crate::{keys, Config, Drill, Runner};

impl BackupsWeb {
    fn record(&self, actor: &str, action: &str, target: &str, data: &Value) {
        let data = data.to_string();
        let wrote = self
            .store
            .write(|c| self.host.audit(c, actor, action, target, &data));
        if wrote.is_err() {
            (self.paths.alert)(&crate::Alert {
                topic: "backups.audit_failed",
                run_id: target.into(),
                error: action.into(),
            });
        }
    }

    pub(crate) fn run_now(&self, actor: &str) -> Response {
        let Ok(Some(k)) = keys::current(&self.store) else {
            return refuse(StatusCode::CONFLICT, "no_key");
        };
        let Ok(cfg) = Config::new(&self.paths.db, &k.recipient) else {
            return refuse(StatusCode::CONFLICT, "no_key");
        };
        let cfg = cfg.work_dir(&self.paths.work);
        let p = &self.paths;
        let runner = Runner::new(self.store.clone(), p.objects.clone(), cfg, p.alert.clone());
        match runner.run("manual") {
            Ok(r) => {
                let out = json!({ "id": r.id, "object_key": r.object_key, "size": r.size, "sha256": r.sha256 });
                self.record(actor, RUN_ACTION, &r.id, &json!({ "ok": true }));
                reply(StatusCode::OK, &out)
            }
            Err(e) => {
                self.record(actor, RUN_ACTION, "backups_runs", &json!({ "ok": false }));
                reply(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &json!({ "error": "run_failed", "detail": e.to_string() }),
                )
            }
        }
    }

    pub(crate) fn drill_now(&self, actor: &str) -> Response {
        let sealer = self.host.sealer();
        let identity = match keys::identity(&self.store, &*sealer) {
            Ok(Some(i)) => i,
            Ok(None) => return refuse(StatusCode::CONFLICT, "no_key"),
            Err(_) => return refuse(StatusCode::INTERNAL_SERVER_ERROR, "key_unreadable"),
        };
        let p = &self.paths;
        let id: Arc<dyn age::Identity + Send + Sync> = Arc::new(identity);
        let drill = Drill::new(
            self.store.clone(),
            p.objects.clone(),
            &p.drills,
            id,
            p.alert.clone(),
        );
        let Ok(o) = drill.drill() else {
            return refuse(StatusCode::INTERNAL_SERVER_ERROR, "drill_not_recorded");
        };
        let path = o.path.as_ref().map(|x| x.display().to_string());
        let out = json!({ "id": o.id, "ok": o.ok(), "run_id": o.run_id, "path": path,
                          "error": o.error, "live": p.db.display().to_string() });
        self.record(
            actor,
            DRILL_ACTION,
            &o.id,
            &json!({ "ok": o.ok(), "path": path }),
        );
        reply(StatusCode::OK, &out)
    }
}
