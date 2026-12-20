//! Public site slice (W1-11): `GET /` and `GET /<slug path>` render the visible content node at that path (`/` = root page `home`) via the skin renderer, as the router's
//! fallback; reserved prefixes stay a bare 404. Only published nodes with published ancestors show; content disabled = no site. Pages are cached by (path, skin), tagged `node:<id>` + `nav`; CSS and W4-08c `islands` from memory; pages wear the visitor's look. W4-05: SEO files (`seo`, `security`, `indexnow`), W4-05b `admin`, W4-05d `publish` pings. BETA-SITE-02: footer `brand`. DS-06: settings `chrome`.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{routing::get, Router};
use lilith_auth::session::Sessions;
use lilith_kernel::plugins::Plugins;
use lilith_plugin_content::RenderCfg;
use lilith_skin::render::{Renderer, Site as SkinSite};
use lilith_skin::{Engine, Pack};
use lilith_store::Store;
mod admin;
pub(crate) mod brand;
mod chrome; // DS-06
mod embeds; // DS-05
mod fonts; // DS-42
mod forms; // DS-14
pub mod indexnow;
pub mod islands;
mod look;
mod minify_js; // DS-99
mod preview; // W7-04a
pub mod publish;
pub mod season;
pub mod security;
mod seo;
mod serve;
pub mod subscribe; // OH-08c: the mail subscribe page wears the site chrome
mod teaser; // UI review #3/#5: the curtain teaser renders bare
/// Paths the site never answers (bare 404 instead of a site page).
const RESERVED: &[&str] = &[
    "admin", "p", "assets", "skin", "healthz", "health", "version",
];
pub const HOME: &str = "home"; // the root page's slug

/// The site's state: store, plugin gate, renderer and the last version seen per path.
pub struct Site {
    store: Store,
    plugins: Arc<Plugins>,
    renderer: Renderer<Arc<Engine>>,
    cfg: RenderCfg,
    seen: Mutex<HashMap<String, String>>,
    menu: Mutex<embeds::Menu>,
    sessions: Sessions,
    /// Pack id -> in-memory sheet file name; `assets` holds the bytes.
    sheets: HashMap<String, String>,
    assets: lilith_kernel::http::MemAssets,
    /// The default pack (a DIY default derives its colours over it) and the DIY cache.
    base: Pack,
    diy: Mutex<look::Diy>,
    season: Mutex<season::Cache>,
    /// Product title (else name) and origin (base URL, no trailing slash).
    name: String,
    origin: String,
    wiring: crate::wire::Wiring, // DS-14: bot fields for no-JS forms
}
impl std::fmt::Debug for Site {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Site").finish_non_exhaustive()
    }
}
/// The default skin (crate::skin), product packs booted from `root`, `page.html` in `skin`'s layout (DS-07).
pub fn engine(root: &std::path::Path, skin: &str) -> Result<Engine, String> {
    let fonts = crate::skin::boot(root, skin)?;
    let pack = crate::skin::pack(&fonts)?;
    let product = [("page.html".to_string(), crate::skin::page(skin, &fonts))].into();
    Engine::new(pack, product, fonts).map_err(|e| e.to_string())
}
/// Build the site for a booted server. Base URL: `https://<domain>`, else localhost.
pub fn site(b: &crate::Booted) -> Result<Arc<Site>, String> {
    let base = match &b.loaded.config.domain {
        Some(d) => format!("https://{}", d.to_ascii_lowercase()),
        None => "http://localhost".to_string(),
    };
    let title = b.loaded.config.display_name(); // DOGFOOD-02
    let mut skin = SkinSite::new(title, &base, &islands::loader().0).map_err(|e| e.to_string())?;
    let engine = Arc::new(engine(b.loaded.data.root(), &b.loaded.config.skin)?);
    let fonts = crate::skin::fonts()?;
    let (sheets, assets) = look::sheets(&fonts)?;
    skin.css_href = format!("/assets/{}", sheets[crate::skin::DEFAULT_ID]);
    let brand = brand::load(b.loaded.data.root()); // BETA-SITE-02, FOOTER-COPY
    (skin.brand, skin.footer_blurb, skin.footer_legal) = (brand.name, brand.blurb, brand.legal);
    skin.og = Box::new(crate::wire::echo::og(title, &b.state.store)); // W4-05c
    publish::wire(b, &base); // W4-05d
    Ok(Arc::new(Site {
        store: b.state.store.clone(),
        plugins: b.state.plugins.clone(),
        renderer: Renderer::new(engine, skin, 256),
        cfg: RenderCfg::default(),
        seen: Mutex::new(HashMap::new()),
        menu: Mutex::new((Vec::new(), false, String::new())),
        sessions: b.state.sessions.clone(),
        sheets,
        assets,
        base: crate::skin::pack(&fonts)?,
        diy: Mutex::new(None),
        season: Mutex::default(),
        name: title.to_string(),
        origin: base,
        wiring: b.wiring.clone(),
    }))
}
/// The fallback router: every request no other route matched.
pub fn router(site: Arc<Site>) -> Router {
    Router::new()
        .route("/skin/{file}", get(look::diy_css))
        .route("/brand/{file}", get(brand::files::serve)) // L1-09: brand.toml [head] icons
        .route("/assets/islands/{*rest}", get(islands::serve))
        .route("/assets/season/{file}", get(season::asset)) // W6-07c
        .route("/assets/skin/{id}/{*file}", get(fonts::serve)) // DS-42
        .merge(seo::routes())
        .merge(admin::routes(&site))
        .merge(season::routes(&site))
        .fallback(page)
        .with_state(site)
}

/// `/` -> `home`; `/a/b/` -> `a/b`; `None` for a reserved or non-slug path.
fn slug_path(uri: &str) -> Option<String> {
    let p = uri.trim_matches('/');
    if p.is_empty() {
        return Some(HOME.into());
    }
    let slug = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    };
    let first = p.split('/').next().unwrap_or("");
    (!RESERVED.contains(&first) && p.split('/').all(slug)).then(|| p.to_string())
}

async fn page(State(site): State<Arc<Site>>, req: Request) -> Response {
    let get = req.method() == Method::GET || req.method() == Method::HEAD;
    let on = site.plugins.is_enabled("content").unwrap_or(false);
    if let Some(r) = get.then(|| site.key_file(req.uri().path())).flatten() {
        return r; // W4-05: the IndexNow key file `/{key}.txt`
    }
    match slug_path(req.uri().path()) {
        Some(path) if get && on => {
            let (look, bare) = (site.look(&req), teaser::bare(&req));
            site.serve(&path, req.uri().query().unwrap_or(""), &look, bare)
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
