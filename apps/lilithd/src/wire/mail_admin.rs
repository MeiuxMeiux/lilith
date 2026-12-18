//! Mail admin config (W1-06): sender/domain/mount URL from config, and the compose
//! templates (built-ins compiled against the default skin, crate::skin).

use lilith_kernel::config::Loaded;
use lilith_plugin_mail::templates::{self, Mailer};

use super::mail::ID;

/// The built-in templates compiled against the default skin (W1-06): compose
/// templates and preview. A compile failure logs and leaves compose plain-text only
/// (templates/preview answer 404, which the UI reads as "no templates").
pub fn mailer(product: &str) -> Option<Mailer> {
    let built = crate::skin::fonts()
        .and_then(|f| crate::skin::pack(&f))
        .and_then(|p| Mailer::new(&p, product, &templates::builtins()).map_err(|e| e.to_string()));
    match built {
        Ok(m) => Some(m),
        Err(e) => {
            tracing::warn!(error = %e, "mail templates off");
            None
        }
    }
}

/// Sender, sending domain and absolute mount URL for the admin API, from config. The
/// origin is `https://<domain>` when configured, else `http://<listen>` (mirrors the
/// content plugin's base URL); `from` is a `no-reply@` on the bare domain.
pub fn cfg(loaded: &Loaded, listen: &str) -> (String, String, String) {
    let domain = loaded
        .config
        .domain
        .clone()
        .unwrap_or_else(|| "localhost".into())
        .to_ascii_lowercase();
    let origin = match &loaded.config.domain {
        Some(_) => format!("https://{domain}"),
        None => format!("http://{}", listen.to_ascii_lowercase()),
    };
    (
        format!("no-reply@{domain}"),
        domain,
        format!("{origin}/p/{ID}"),
    )
}
