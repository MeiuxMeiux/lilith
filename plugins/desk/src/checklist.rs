//! The publish checklist. Blocking checks: headline, at least [`MIN_WORDS`] words, a
//! splash image key, a byline, no affiliate-tagged links, no email address or phone
//! number in the body. Momus: a heavy verdict blocks machine drafts and only advises
//! on human ones.

use lilith_momus::{lint, thresholds, verdict, Kind as Prose, Verdict};
use serde::Serialize;
use serde_json::Value;

use crate::desk::Desk;
use crate::error::{Error, Result};
use crate::model::{Kind, Origin, Story, REVIEW};
use crate::text;

/// Fewest words a story may publish with.
pub const MIN_WORDS: usize = 300;
/// Most blocks a story body may hold (content's own cap applies on publish too).
pub const MAX_BLOCKS: usize = 2000;

/// One checklist line. `blocking` failures stop a publish; others advise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub ok: bool,
    pub blocking: bool,
    pub detail: String,
}

fn check(id: &'static str, ok: bool, detail: impl Into<String>) -> Check {
    let detail = detail.into();
    Check {
        id,
        ok,
        blocking: true,
        detail,
    }
}

/// The body as a block list, or [`Error::Bad`].
pub fn blocks_of(body: &Value) -> Result<Vec<Value>> {
    match body {
        Value::Array(a) if a.len() <= MAX_BLOCKS => Ok(a.clone()),
        Value::Array(_) => Err(Error::Bad(format!("at most {MAX_BLOCKS} blocks"))),
        _ => Err(Error::Bad("body must be a JSON array of blocks".into())),
    }
}

/// Run every check on `s`.
pub fn run(s: &Story) -> Vec<Check> {
    let doc = blocks_of(&s.body).unwrap_or_default();
    let (body, mut links) = text::collect(&doc);
    links.extend(text::bare_urls(&body).into_iter().map(String::from));
    let words = body.split_whitespace().count();
    let tagged: Vec<&String> = links.iter().filter(|l| text::affiliate(l)).collect();
    let prose = match s.kind {
        Kind::News => Prose::News,
        _ => Prose::Article,
    };
    let v = verdict(&lint(&body, prose), &thresholds(prose));
    let mut momus = check(
        "momus",
        v != Verdict::Heavy,
        format!("verdict {}", v.name()),
    );
    momus.blocking = s.origin == Origin::Machine;
    vec![
        check("headline", !s.headline.trim().is_empty(), "a headline"),
        check(
            "words",
            words >= MIN_WORDS,
            format!("{words} of {MIN_WORDS} words"),
        ),
        check("splash", !s.splash.trim().is_empty(), "a splash image key"),
        check("byline", !s.byline.trim().is_empty(), "a byline"),
        check(
            "affiliate",
            tagged.is_empty(),
            format!("{} affiliate-tagged links", tagged.len()),
        ),
        check(
            "email",
            !text::has_email(&body),
            "no email address in the body",
        ),
        check(
            "phone",
            !text::has_phone(&body),
            "no phone number in the body",
        ),
        momus,
    ]
}

/// The failed checks that stop a publish.
pub fn blocking(checks: &[Check]) -> Vec<Check> {
    checks
        .iter()
        .filter(|c| c.blocking && !c.ok)
        .cloned()
        .collect()
}

impl Desk {
    /// The checklist for story `id` (`desk.review`).
    pub fn checklist(&self, actor: &str, id: &str) -> Result<Vec<Check>> {
        self.need(actor, REVIEW)?;
        let s = self.store.read(|c| Ok(crate::desk::story_in(c, id)))??;
        Ok(run(&s))
    }
}
