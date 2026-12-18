//! OH-07 PUT /admin/api/pages/{id}/post (see pages_post): validate all, then write.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_plugin_content::discover::{tags::tag_key, Discover};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};

use super::super::{audit, gate, tree_err};
use super::{fields, media, P};
use crate::state::{err, internal, json};
use crate::wire::pages::EDIT;

const BAD: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;
const EXCERPT_MAX: usize = 200;
const TAGS_MAX: usize = 12;

/// Absent = keep; `null` = clear; an object = set.
fn some<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<Pick>>, D::Error> {
    Option::<Pick>::deserialize(d).map(Some)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Patch {
    excerpt: Option<String>,
    #[serde(default, deserialize_with = "some")]
    cover: Option<Option<Pick>>,
    tags: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pick {
    media: String,
    alt: String,
}

pub(super) async fn write(
    State(p): State<P>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Patch>,
) -> Response {
    if let Err(r) = gate(&p.st, s.user, EDIT) {
        return *r;
    }
    if b.excerpt.is_none() && b.cover.is_none() && b.tags.is_none() {
        return err(BAD, "empty");
    }
    if let Err(e) = p.st.tree.get(&id) {
        return tree_err(e);
    }
    let excerpt = b.excerpt.as_deref().map(str::trim);
    if excerpt.is_some_and(|e| e.chars().count() > EXCERPT_MAX) {
        return err(BAD, "bad_excerpt");
    }
    let on = p.st.app.plugins.is_enabled("media").unwrap_or(false);
    let cover = match &b.cover {
        Some(Some(c)) if !c.alt.trim().is_empty() => {
            match media::cover(&p.media, on, &c.media, c.alt.trim()) {
                Some(v) => Some(Some(v.to_string())),
                None => return err(BAD, "bad_cover"),
            }
        }
        Some(Some(_)) => return err(BAD, "bad_cover"),
        Some(None) => Some(None),
        None => None,
    };
    if let Some(tags) = &b.tags {
        if tags.len() > TAGS_MAX {
            return err(BAD, "too_many_tags");
        }
        if let Some(t) = tags.iter().find(|t| tag_key(t).is_err()) {
            return json(BAD, json!({ "error": "bad_tag", "tag": t }));
        }
        if p.disc.is_none() {
            return internal("no site origin for tags");
        }
    }
    let set = |key: &str, v: Option<&str>| match v.filter(|v| !v.is_empty()) {
        Some(v) => p.st.tree.set_setting(&id, key, v),
        None => p.st.tree.clear_setting(&id, key),
    };
    if let Some(e) = excerpt {
        if let Err(e) = set("summary", Some(e)) {
            return tree_err(e);
        }
    }
    if let Some(c) = &cover {
        if let Err(e) = set("cover", c.as_deref()) {
            return tree_err(e);
        }
    }
    if let (Some(tags), Some(d)) = (&b.tags, &p.disc) {
        if let Err(e) = retag(&p, d, &id, tags) {
            return internal(e);
        }
    }
    let out = match fields(&p, &id) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    match audit(&p.st, s.user, "post", &id, out.clone()) {
        Ok(()) => json(StatusCode::OK, out),
        Err(r) => *r,
    }
}

/// Make the node's active tags exactly `want` (matched case-insensitively).
fn retag(p: &P, d: &Discover, id: &str, want: &[String]) -> Result<(), String> {
    let have = fields(p, id).map_err(|_| "read tags".to_string())?;
    let keys: Vec<String> = want.iter().filter_map(|t| tag_key(t).ok()).collect();
    for t in have["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !keys.contains(&t.to_lowercase()) {
            d.untag(id, t).map_err(|e| e.to_string())?;
        }
    }
    want.iter()
        .try_for_each(|t| d.tag(id, t).map_err(|e| e.to_string()))
}
