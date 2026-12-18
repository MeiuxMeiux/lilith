//! A configurable Nocturne guestbook plugin for the SDK tests.
#![allow(dead_code)]

use axum::routing::get;
use axum::Router;
use lilith_sdk::{EventHandler, JobHandler, MigrationSrc, Plugin};

pub const MANIFEST: &str = include_str!("../fixtures/nocturne/plugin.toml");

pub const V1: &str = "CREATE TABLE IF NOT EXISTS nocturne_guestbook_entries (
    id INTEGER PRIMARY KEY, body TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS nocturne_guestbook_entries_body
    ON nocturne_guestbook_entries (body);";

/// Leaks `s` so tests can build `&'static str` manifests and SQL on the fly.
pub fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The fixture manifest with `from` replaced by `to`.
pub fn manifest_with(from: &str, to: &str) -> &'static str {
    assert!(MANIFEST.contains(from), "fixture lacks {from:?}");
    leak(MANIFEST.replacen(from, to, 1))
}

#[derive(Debug, Clone)]
pub struct Guestbook {
    pub manifest: &'static str,
    pub sql: &'static str,
    pub job_kind: &'static str,
    pub extra_caps: Vec<String>,
}

impl Default for Guestbook {
    fn default() -> Self {
        Self {
            manifest: MANIFEST,
            sql: V1,
            job_kind: "nocturne-guestbook.digest",
            extra_caps: vec!["mail:send".into()],
        }
    }
}

impl Plugin for Guestbook {
    fn manifest(&self) -> &'static str {
        self.manifest
    }
    fn required_capabilities(&self) -> Vec<String> {
        self.extra_caps.clone()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: self.sql,
        }]
    }
    fn routes(&self) -> Option<Router> {
        Some(Router::new().route("/hello", get(|| async { "hello from nocturne" })))
    }
    fn jobs(&self) -> Vec<JobHandler> {
        vec![JobHandler::new(self.job_kind, |_| Ok(()))]
    }
    fn events(&self) -> Vec<EventHandler> {
        vec![EventHandler::new("user.created", |_| {})]
    }
}
