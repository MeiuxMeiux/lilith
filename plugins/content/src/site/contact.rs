//! Contact lines for the footer from the content settings (`contact.*`).

use super::Settings;

impl Settings {
    /// Contact lines as (text, href): email, phone, booking link, location.
    pub fn contact(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Some(e) = self.get("contact.email").filter(|e| email(e)) {
            out.push((e.clone(), format!("mailto:{e}")));
        }
        if let Some(p) = self.get("contact.phone") {
            let digits: String = p.chars().filter(char::is_ascii_digit).collect();
            let href = if p.starts_with('+') && !digits.is_empty() {
                format!("tel:+{digits}")
            } else {
                String::new()
            };
            out.push((p, href));
        }
        if let Some(b) = self
            .get("contact.booking_url")
            .filter(|u| u.starts_with("https://") || lilith_skin::render::site_path(u))
        {
            let label = self
                .get("contact.booking_label")
                .unwrap_or_else(|| "Booking".into());
            out.push((label, b));
        }
        if let Some(c) = self.get("contact.location") {
            out.push((c, String::new()));
        }
        out
    }
}

/// A plain `local@host.tld` address (no spaces, quotes, angle brackets or `?`).
fn email(e: &str) -> bool {
    let Some((local, host)) = e.split_once('@') else {
        return false;
    };
    let bad = |s: &str| s.is_empty() || s.contains(['@', ' ', '"', '<', '>', '?', '&', '\\']);
    !bad(local) && !bad(host) && host.contains('.')
}
