//! Compile layered templates (product > skin > default) into a sandboxed minijinja env.
use crate::{pack::Pack, SkinError};
use minijinja::{value::Serde, AutoEscape, Environment, Value};
use serde::Serialize;
use std::collections::BTreeMap;

pub const FUEL: u64 = 200_000;
pub const RECURSION: usize = 32;

pub struct Compiled {
    pub id: String,
    pub name: String,
    pub css: String,
    env: Environment<'static>,
}

impl std::fmt::Debug for Compiled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compiled").field("id", &self.id).finish()
    }
}

impl Compiled {
    /// In-memory loader only: every template is added by name from the three layers,
    /// so `include`/`extends` can reach nothing else. No loader, no path join.
    pub fn build(
        default: &Pack,
        skin: &Pack,
        product: &BTreeMap<String, String>,
    ) -> Result<Self, SkinError> {
        let mut layered: BTreeMap<&str, &str> = BTreeMap::new();
        let layers = [&default.templates, &skin.templates, product];
        for layer in layers {
            for (k, v) in layer {
                layered.insert(k, v); // later layer wins
            }
        }
        let mut env = Environment::new();
        env.set_auto_escape_callback(|_| AutoEscape::Html);
        env.set_fuel(Some(FUEL));
        env.set_recursion_limit(RECURSION);
        for (name, src) in layered {
            env.add_template_owned(name.to_string(), src.to_string())
                .map_err(|e| SkinError::Template {
                    name: name.into(),
                    msg: e.to_string(),
                })?;
        }
        env.add_global("tokens", Value::from(Serde(&skin.tokens)));
        env.add_global(
            "skin",
            Value::from(Serde(Meta {
                id: &skin.manifest.id,
                name: &skin.manifest.name,
            })),
        );
        Ok(Self {
            id: skin.manifest.id.clone(),
            name: skin.manifest.name.clone(),
            css: match skin.motion.css() {
                p if p.is_empty() => skin.css.clone(),
                p => format!("{}\n{p}\n", skin.css.trim_end()),
            },
            env,
        })
    }

    pub fn render(&self, template: &str, ctx: impl Serialize) -> Result<String, SkinError> {
        let err = |e: minijinja::Error| SkinError::Template {
            name: template.into(),
            msg: e.to_string(),
        };
        self.env
            .get_template(template)
            .map_err(err)?
            .render(Serde(ctx))
            .map_err(err)
    }
}

#[derive(Serialize)]
struct Meta<'a> {
    id: &'a str,
    name: &'a str,
}
