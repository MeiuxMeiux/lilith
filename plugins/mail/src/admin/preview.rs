//! Template catalog and preview for compose (card M8-05c). Read-only: nothing is queued.
//!
//! - `GET /admin/templates` -> `{items: [{id, name, title, subject, vars: [name],
//!   schema: [{name, required, sample}]}]}`; `name` = id (the key the UI selects by).
//!   No mailer configured = 404, which the UI reads as "plain text only".
//! - `POST /admin/preview {template, vars, theme}` -> `{template, theme, subject, html,
//!   text}`, rendered by the M8-03a [`Mailer`](crate::templates::Mailer): every value is
//!   auto-escaped in the HTML. A missing required variable is 422 with its name.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::{Admin, Reply};
use crate::templates::{builtins, Template, TemplateError, Theme};

/// "order-sent" -> "Order sent".
fn title(id: &str) -> String {
    let words = id.replace('-', " ");
    let mut c = words.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

pub fn list(admin: &Admin<'_>) -> Reply {
    let Some(mailer) = admin.mailer else {
        return Reply::not_found();
    };
    let owned;
    let defs: &[Template] = match admin.templates {
        Some(t) => t,
        None => {
            owned = builtins();
            &owned
        }
    };
    let items: Vec<Value> = mailer
        .ids()
        .map(|id| {
            let def = defs.iter().find(|t| t.id == id);
            let vars = def.map(|t| t.vars.as_slice()).unwrap_or_default();
            json!({
                "id": id,
                "name": id,
                "title": title(id),
                "subject": def.map(|t| t.subject.as_str()),
                "vars": vars.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
                "schema": vars.iter().map(|v| json!({
                    "name": v.name, "required": v.required, "sample": v.sample,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Reply::ok(json!({ "items": items }))
}

pub fn preview(admin: &Admin<'_>, b: &Value) -> Reply {
    let Some(mailer) = admin.mailer else {
        return Reply::not_found();
    };
    let Some(id) = b["template"].as_str().filter(|s| !s.is_empty()) else {
        return Reply::bad("template_required");
    };
    let mut vars = BTreeMap::new();
    if let Some(o) = b["vars"].as_object() {
        for (k, v) in o {
            let Some(s) = v.as_str() else {
                return Reply::unprocessable("bad_var", json!({ "var": k }));
            };
            vars.insert(k.clone(), s.to_owned());
        }
    } else if !b["vars"].is_null() {
        return Reply::bad("vars_must_be_object");
    }
    let theme = match b["theme"].as_str() {
        Some("light") => Theme::Light,
        _ => Theme::Dark,
    };
    match mailer.render(id, &vars, theme) {
        Ok(r) => Reply::ok(json!({
            "template": id, "theme": theme.as_str(),
            "subject": r.subject, "html": r.html, "text": r.text,
        })),
        Err(e) => refusal(e),
    }
}

fn refusal(e: TemplateError) -> Reply {
    let var = |code: &str, name: String| Reply::unprocessable(code, json!({ "var": name }));
    match e {
        TemplateError::UnknownTemplate(_) => Reply::not_found(),
        TemplateError::MissingVar { name, .. } => var("missing_var", name),
        TemplateError::UnknownVar { name, .. } => var("unknown_var", name),
        TemplateError::ValueTooLong { name, .. } => var("value_too_long", name),
        TemplateError::BadHref { .. } => Reply::unprocessable("bad_href", Value::Null),
        TemplateError::BadDefinition { .. } | TemplateError::Skin(_) => Reply::failed(),
    }
}
