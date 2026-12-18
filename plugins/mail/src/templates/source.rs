//! Template definition -> generated minijinja sources (subject, html, text).

use std::collections::BTreeSet;

use super::text::{name_ok, segments, Seg};
use super::{layout, MailBlock, Template, TemplateError, PRODUCT_VAR};

/// Literal table and href segments a compiled template renders with.
pub struct Def {
    pub tpl: Template,
    pub lits: Vec<String>,
    pub hrefs: Vec<Vec<Seg>>,
}

/// Turn text into a chain of `l[i]` / `v["name"]` lookups; literals go to `lits`.
fn chain(t: &Template, s: &str, lits: &mut Vec<String>) -> Result<String, TemplateError> {
    let bad = |msg| TemplateError::BadDefinition {
        template: t.id.clone(),
        msg,
    };
    let mut out = String::new();
    for seg in segments(s).map_err(bad)? {
        match seg {
            Seg::Lit(l) => {
                out.push_str(&format!("{{{{ l[{}] }}}}", lits.len()));
                lits.push(l);
            }
            Seg::Var(n) if n == PRODUCT_VAR || t.vars.iter().any(|v| v.name == n) => {
                out.push_str(&format!("{{{{ v[\"{n}\"] }}}}"));
            }
            Seg::Var(name) => {
                return Err(TemplateError::UnknownVar {
                    template: t.id.clone(),
                    name,
                })
            }
        }
    }
    Ok(out)
}

/// Generated (subject, html, text) sources plus the literal table and href segments.
pub fn generate(t: &Template) -> Result<([String; 3], Def), TemplateError> {
    let bad = |msg: String| TemplateError::BadDefinition {
        template: t.id.clone(),
        msg,
    };
    let mut names = BTreeSet::new();
    for v in &t.vars {
        if !name_ok(&v.name) || v.name == PRODUCT_VAR || !names.insert(v.name.as_str()) {
            return Err(bad(format!("bad or duplicate variable '{}'", v.name)));
        }
    }
    let (mut lits, mut hrefs) = (Vec::new(), Vec::new());
    let subject = chain(t, &t.subject, &mut lits)?;
    let (mut html, mut text) = (String::new(), String::new());
    for b in &t.blocks {
        let inner = match b {
            MailBlock::Heading(s) | MailBlock::Paragraph(s) | MailBlock::Small(s) => {
                chain(t, s, &mut lits)?
            }
            MailBlock::Button { label, href } => {
                chain(t, href, &mut Vec::new())?; // declared-variable check only
                hrefs.push(segments(href).map_err(bad)?);
                chain(t, label, &mut lits)?
            }
            MailBlock::Divider => String::new(),
        };
        let h = hrefs.len().saturating_sub(1);
        html.push_str(&layout::html(b, &inner, h));
        text.push_str(&layout::text(b, &inner, h));
    }
    let srcs = [subject, layout::wrap_html(&html), layout::wrap_text(&text)];
    Ok((
        srcs,
        Def {
            tpl: t.clone(),
            lits,
            hrefs,
        },
    ))
}

/// Absolute http(s) or mailto, no whitespace or controls anywhere.
pub fn href_ok(h: &str) -> bool {
    let l = h.to_ascii_lowercase();
    let scheme = l.starts_with("https://") || l.starts_with("http://") || l.starts_with("mailto:");
    scheme && h.len() > 8 && !h.chars().any(|c| c.is_whitespace() || c.is_control())
}
