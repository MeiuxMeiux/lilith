//! An archive HTTP API as a source. The plugin never opens a socket: the host's
//! [`Fetch`] sends the request through lilith-egress (capability `dantalion:archive`,
//! hosts the product lists, timeouts, size cap), so the base URL lives in the host's
//! egress setup and tests replay recorded bodies. Paths and the community parameter
//! name are settings ([`ArchiveApi`]); the response is a JSON array or `{"data": [...]}`.

use std::sync::Arc;

use serde_json::Value;

use super::{window, PageReq, Source};
use crate::item::{Kind, RawItem};

/// The host's GET through egress: `path_and_query` in, response body out.
pub trait Fetch: Send + Sync {
    fn get(&self, path_and_query: &str) -> std::result::Result<String, String>;
}

/// Where the archive answers and what it calls the community parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveApi {
    pub posts: String,
    pub comments: String,
    pub community_param: String,
}

impl Default for ArchiveApi {
    fn default() -> Self {
        Self {
            posts: "/api/posts/search".into(),
            comments: "/api/comments/search".into(),
            community_param: "community".into(),
        }
    }
}

impl ArchiveApi {
    /// The request path for `req` (community names are `[A-Za-z0-9_]`, no escaping needed).
    pub fn path(&self, req: &PageReq<'_>) -> String {
        let base = match req.kind {
            Kind::Post => &self.posts,
            Kind::Comment => &self.comments,
        };
        let mut q = format!(
            "{base}?{}={}&after={}&limit={}&sort=desc",
            self.community_param, req.community, req.after, req.limit
        );
        if let Some(b) = req.before {
            q.push_str(&format!("&before={b}"));
        }
        q
    }
}

/// The archive source: [`ArchiveApi`] over a host [`Fetch`].
#[derive(Clone)]
pub struct ArchiveSource {
    id: String,
    api: ArchiveApi,
    fetch: Arc<dyn Fetch>,
}

impl std::fmt::Debug for ArchiveSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArchiveSource")
            .field("id", &self.id)
            .field("api", &self.api)
            .finish()
    }
}

impl ArchiveSource {
    pub fn new(id: &str, api: ArchiveApi, fetch: Arc<dyn Fetch>) -> Self {
        let id = id.into();
        Self { id, api, fetch }
    }
}

impl Source for ArchiveSource {
    fn id(&self) -> &str {
        &self.id
    }

    fn page(&self, req: &PageReq<'_>) -> std::result::Result<Vec<RawItem>, String> {
        let body = self.fetch.get(&self.api.path(req))?;
        let v: Value =
            serde_json::from_str(&body).map_err(|e| format!("bad json at {}", e.line()))?;
        let list = match v {
            Value::Array(a) => a,
            Value::Object(mut o) => match o.remove("data") {
                Some(Value::Array(a)) => a,
                _ => return Err("no data array".into()),
            },
            _ => return Err("not a list".into()),
        };
        let items = list
            .iter()
            .filter_map(|o| RawItem::from_json(o, Some(req.kind), req.community))
            .collect();
        Ok(window(items, req))
    }
}
