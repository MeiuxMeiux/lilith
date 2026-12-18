//! Response security headers and the dotfile probe (/.env, /.git/HEAD must not be
//! served). Bodies of probed dotfiles are never echoed: only status and type.

use super::fetch::Fetcher;
use crate::doctor::Check;
use lilith_egress::Response;
use url::Url;

pub fn headers(r: &Response) -> Vec<Check> {
    let csp = r.header("content-security-policy").unwrap_or("");
    let mut out = vec![if csp.is_empty() {
        Check::warn(
            "headers.csp",
            "no Content-Security-Policy",
            "send a strict Content-Security-Policy header",
        )
    } else {
        Check::pass("headers.csp", "Content-Security-Policy present")
    }];
    let nosniff = r
        .header("x-content-type-options")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("nosniff"));
    out.push(if nosniff {
        Check::pass("headers.nosniff", "X-Content-Type-Options: nosniff")
    } else {
        Check::warn(
            "headers.nosniff",
            "no X-Content-Type-Options: nosniff",
            "send X-Content-Type-Options: nosniff",
        )
    });
    let fa = csp.to_ascii_lowercase().contains("frame-ancestors");
    out.push(match (fa, r.header("x-frame-options")) {
        (true, _) => Check::pass("headers.framing", "CSP frame-ancestors set"),
        (false, Some(x)) => Check::pass("headers.framing", format!("X-Frame-Options: {x}")),
        (false, None) => Check::warn(
            "headers.framing",
            "neither CSP frame-ancestors nor X-Frame-Options",
            "add frame-ancestors 'none' (or 'self') to the CSP",
        ),
    });
    let hsts = r
        .header("strict-transport-security")
        .unwrap_or("")
        .to_ascii_lowercase();
    let age: u64 = hsts
        .split(';')
        .find_map(|p| {
            p.trim()
                .strip_prefix("max-age=")
                .and_then(|v| v.trim_matches('"').parse().ok())
        })
        .unwrap_or(0);
    out.push(if age > 0 {
        Check::pass(
            "headers.hsts",
            format!("Strict-Transport-Security max-age={age}"),
        )
    } else {
        Check::warn(
            "headers.hsts",
            "no Strict-Transport-Security with max-age > 0",
            "send Strict-Transport-Security: max-age=31536000",
        )
    });
    out
}

/// The file's own bytes, not an HTML fallback page answering every path.
fn looks_real(path: &str, r: &Response) -> bool {
    let ty = r.header("content-type").unwrap_or("").to_ascii_lowercase();
    match path {
        "/.git/HEAD" => {
            r.body.starts_with(b"ref: ")
                || (r.body.len() >= 40 && r.body[..40].iter().all(u8::is_ascii_hexdigit))
        }
        _ => !ty.starts_with("text/html"),
    }
}

pub fn dotfiles(f: &Fetcher, base: &Url) -> Vec<Check> {
    [("dotfiles.env", "/.env"), ("dotfiles.git", "/.git/HEAD")]
        .iter()
        .map(|(id, path)| {
            let Ok(u) = base.join(path) else {
                return Check::warn(
                    id,
                    format!("cannot build {path} url"),
                    "check the url by hand",
                );
            };
            match f.get(&u) {
                Ok(r) if r.status == 200 && looks_real(path, &r) => Check::fail(
                    id,
                    format!("{path} is served (200)"),
                    format!("block {path} at the web server and rotate anything it exposed"),
                ),
                Ok(r) if r.status == 200 => Check::warn(
                    id,
                    format!("{path} answers 200 with an HTML page"),
                    format!("return 404 for {path} instead of a fallback page"),
                ),
                Ok(r) => Check::pass(id, format!("{path} -> {}", r.status)),
                Err(e) => Check::warn(id, format!("{path} not checked: {e}"), "check it by hand"),
            }
        })
        .collect()
}
