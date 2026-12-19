//! Apply a starter, additively: enable its plugins in order (already on = left alone; each
//! switch audited like the plugins panel), import its pages through the content import
//! (merge only), set its skin only while no skin revision exists, then one `starter.apply`
//! audit row. The page files are written into a NEW folder `<data>/starters/<id>-<ms>`
//! (kept, never deleted) so the import reads them like any portable folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lilith_kernel::plugins::state::Switch;
use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Clock, Portable, RenderCfg};
use lilith_store::Conn;
use serde::Serialize;
use serde_json::json;

use super::Starter;
use crate::skin::settings::{Base, SkinSettings, KEY as SKIN_KEY};
use crate::state::AppState;

/// What applying did; the wizard shows it.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Applied {
    pub id: String,
    /// Switched on now.
    pub enabled: Vec<String>,
    /// Already on (left alone).
    pub already: Vec<String>,
    /// The skin set now; `None` = the starter has none, or an admin already chose one.
    pub skin: Option<String>,
    /// Page paths added; skipped = identical, kept = a different node already there.
    pub added: Vec<String>,
    pub skipped: Vec<String>,
    pub kept: Vec<String>,
}

/// Why a starter did not apply.
#[derive(Debug)]
pub enum Refused {
    /// This build lacks these plugins; nothing was changed.
    Unavailable(Vec<String>),
    /// A plugin switch failed (earlier switches stay on: enabling is additive).
    Plugin(String, lilith_kernel::plugins::Error),
    Other(String),
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// A NEW folder under `<data>/starters` (a taken name gets a counter, never reused).
fn fresh(data: &Path, id: &str) -> Result<PathBuf, String> {
    let root = data.join("starters");
    fs::create_dir_all(&root).map_err(|e| format!("starters dir: {e}"))?;
    let ms = now_ms();
    for n in 0..100 {
        let dir = root.join(format!("{id}-{ms}-{n}"));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("starter folder: {e}")),
        }
    }
    Err("starter folder: no free name".into())
}

/// Write the pages as fixture files, convert them, return the portable folder.
fn folder(data: &Path, s: &Starter) -> Result<PathBuf, String> {
    let dir = fresh(data, &s.id)?;
    let pages = dir.join("pages");
    fs::create_dir(&pages).map_err(|e| e.to_string())?;
    for p in &s.pages {
        let slug = p.get("slug").and_then(|v| v.as_str()).unwrap_or_default();
        let text = toml::to_string(p).map_err(|e| e.to_string())?;
        let file = pages.join(format!("{slug}.toml"));
        let mut f = fs::File::create_new(&file).map_err(|e| format!("{slug}: {e}"))?;
        std::io::Write::write_all(&mut f, text.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = dir.join("import");
    convert(&dir, &out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Set the starter's skin only when no revision exists yet (an admin choice always wins).
fn skin(c: &Conn<'_>, s: &Starter, actor: &str) -> lilith_store::Result<Option<String>> {
    let Some(id) = s.skin.as_deref().filter(|id| crate::skin::known(id)) else {
        return Ok(None);
    };
    let any: Option<(i64,)> = c.opt(
        "SELECT rev FROM plugin_settings_revs WHERE plugin = ?1 LIMIT 1",
        [SKIN_KEY],
    )?;
    if any.is_some() {
        return Ok(None);
    }
    let set = SkinSettings {
        default: Base::Pack(id.into()),
        ..SkinSettings::default()
    };
    crate::settings::db::insert(c, SKIN_KEY, &json!(set).to_string(), actor)?;
    Ok(Some(id.to_string()))
}

/// Apply `s` as `actor`. Runs blocking work: call it on the heavy pool.
pub fn apply(st: &AppState, s: &Starter, actor: &str) -> Result<Applied, Refused> {
    let missing = s.missing(|p| st.plugins.manifest(p).is_some());
    if !missing.is_empty() {
        return Err(Refused::Unavailable(missing));
    }
    let mut out = Applied {
        id: s.id.clone(),
        ..Applied::default()
    };
    for p in &s.plugins {
        let on = st
            .plugins
            .is_enabled(p)
            .map_err(|e| Refused::Plugin(p.clone(), e))?;
        if on {
            out.already.push(p.clone());
            continue;
        }
        let audit = |c: &Conn<'_>, sw: Switch<'_>| crate::plugins::chain(c, actor, sw);
        st.plugins
            .enable_with(p, &audit)
            .map_err(|e| Refused::Plugin(p.clone(), e))?;
        out.enabled.push(p.clone());
    }
    let dir = folder(&st.data, s).map_err(Refused::Other)?;
    let clock: Clock = Arc::new(now_ms);
    let port = Portable::new(st.store.clone(), clock, RenderCfg::default());
    let r = port
        .import(&dir)
        .map_err(|e| Refused::Other(e.to_string()))?;
    out.added = r.added;
    out.skipped = r.skipped;
    out.kept = r.conflicts.iter().map(|c| c.path.clone()).collect();
    let applied = st.store.write(|c| {
        let set = skin(c, s, actor)?;
        let data = json!({ "enabled": out.enabled, "skin": set, "added": out.added.len() });
        crate::audit::append_on(c, actor, "starter.apply", &s.id, &data.to_string())?;
        Ok(set)
    });
    out.skin = applied.map_err(|e| Refused::Other(e.to_string()))?;
    Ok(out)
}
