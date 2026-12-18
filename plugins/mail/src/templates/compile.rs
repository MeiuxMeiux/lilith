//! Build generated sources into lilith-skin's sandboxed env and render them.

use std::collections::BTreeMap;

use lilith_skin::{Compiled, Pack};
use serde_json::{json, Value};

use super::source::{generate, href_ok, Def};
use super::text::{esc_attr, fill, name_ok, one_line, unescape};
use super::{palette, Template, TemplateError, Theme, MAX_VALUE, PRODUCT_VAR};

/// A rendered message: header-safe subject, HTML body, plain-text twin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub subject: String,
    pub html: String,
    pub text: String,
}

/// Templates compiled against one skin. Rebuild it when the active skin changes.
pub struct Mailer {
    env: Compiled,
    product: String,
    colors: [Value; 2],
    font: String,
    defs: BTreeMap<String, Def>,
}

impl std::fmt::Debug for Mailer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<&String> = self.defs.keys().collect();
        f.debug_struct("Mailer").field("templates", &ids).finish()
    }
}

impl Mailer {
    /// Compile `templates` against `skin`; `product` is the `{{ product }}` value.
    pub fn new(skin: &Pack, product: &str, templates: &[Template]) -> Result<Self, TemplateError> {
        let (mut srcs, mut defs) = (BTreeMap::new(), BTreeMap::new());
        for t in templates {
            if !name_ok(&t.id) || defs.contains_key(&t.id) {
                let msg = "bad or duplicate template id".to_string();
                return Err(TemplateError::BadDefinition {
                    template: t.id.clone(),
                    msg,
                });
            }
            let ([s, h, x], def) = generate(t)?;
            for (ext, src) in [("subject", s), ("html", h), ("txt", x)] {
                srcs.insert(format!("mail/{}.{ext}", t.id), src);
            }
            defs.insert(t.id.clone(), def);
        }
        let env =
            Compiled::build(skin, skin, &srcs).map_err(|e| TemplateError::Skin(e.to_string()))?;
        let colors = [
            palette::colors(skin, Theme::Dark)?,
            palette::colors(skin, Theme::Light)?,
        ];
        let (product, font) = (product.to_string(), palette::font(skin));
        Ok(Self {
            env,
            product,
            colors,
            font,
            defs,
        })
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.defs.keys().map(String::as_str)
    }

    /// Preview with each variable's sample value.
    pub fn preview(&self, id: &str, theme: Theme) -> Result<Rendered, TemplateError> {
        let def = self
            .defs
            .get(id)
            .ok_or_else(|| TemplateError::UnknownTemplate(id.into()))?;
        let vars = def
            .tpl
            .vars
            .iter()
            .map(|v| (v.name.clone(), v.sample.clone()))
            .collect();
        self.render(id, &vars, theme)
    }

    /// Render with `vars`. Unknown, missing-required or oversize values are refused.
    pub fn render(
        &self,
        id: &str,
        vars: &BTreeMap<String, String>,
        theme: Theme,
    ) -> Result<Rendered, TemplateError> {
        let def = self
            .defs
            .get(id)
            .ok_or_else(|| TemplateError::UnknownTemplate(id.into()))?;
        let t = &def.tpl;
        let e = |name: &str| (t.id.clone(), name.to_string());
        for (k, val) in vars {
            let Some(_) = t.vars.iter().find(|v| &v.name == k) else {
                let (template, name) = e(k);
                return Err(TemplateError::UnknownVar { template, name });
            };
            if val.len() > MAX_VALUE {
                let (template, name) = e(k);
                return Err(TemplateError::ValueTooLong { template, name });
            }
        }
        let mut v = BTreeMap::new();
        for d in &t.vars {
            let val = vars.get(&d.name).map(String::as_str).unwrap_or("");
            if d.required && val.trim().is_empty() {
                let (template, name) = e(&d.name);
                return Err(TemplateError::MissingVar { template, name });
            }
            v.insert(d.name.clone(), val.to_string());
        }
        v.insert(PRODUCT_VAR.to_string(), self.product.clone());
        let get = |n: &str| v.get(n).cloned().unwrap_or_default();
        let h: Vec<String> = def
            .hrefs
            .iter()
            .map(|s| fill(s, get).trim().to_string())
            .collect();
        if !h.iter().all(|x| href_ok(x)) {
            return Err(TemplateError::BadHref {
                template: t.id.clone(),
            });
        }
        let hx: Vec<String> = h.iter().map(|x| esc_attr(x)).collect();
        let c = &self.colors[usize::from(theme == Theme::Light)];
        let mut ctx = json!({ "l": def.lits, "v": v, "h": hx, "hr": h, "c": c, "font": self.font });
        let run = |ext: &str, ctx: &Value| {
            self.env
                .render(&format!("mail/{id}.{ext}"), ctx)
                .map_err(|e| TemplateError::Skin(e.to_string()))
        };
        let subject = one_line(&unescape(&run("subject", &ctx)?));
        ctx["subject"] = Value::from(subject.clone());
        Ok(Rendered {
            html: run("html", &ctx)?,
            text: unescape(&run("txt", &ctx)?),
            subject,
        })
    }
}
