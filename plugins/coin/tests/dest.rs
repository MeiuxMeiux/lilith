//! The URL rule: https, a public host name, no credentials, no port, no private address.

use lilith_plugin_coin::dest::{check, MAX_LEN};

#[test]
fn takes_public_https_urls() {
    for ok in [
        "https://nocturne.example/listen",
        "https://www.nocturne.example/a?b=c#d",
        "  https://nocturne.example  ",
    ] {
        assert!(check(ok).is_ok(), "{ok}");
    }
}

#[test]
fn refuses_everything_else() {
    let long = format!("https://nocturne.example/{}", "a".repeat(MAX_LEN));
    for bad in [
        "",
        "http://nocturne.example/",
        "javascript:alert(1)",
        "ftp://nocturne.example/",
        "nocturne.example/listen",
        "https://user:pw@nocturne.example/",
        "https://nocturne.example:8443/",
        "https://localhost/",
        "https://printer.local/",
        "https://db.internal/",
        "https://intranet/",
        "https://127.0.0.1/",
        "https://10.0.0.8/",
        "https://169.254.169.254/latest/meta-data",
        "https://[::1]/",
        "https://[fd00::1]/",
        "https://93.184.215.14/",
        "https://nocturne.example/\nx",
        "https://LOCALHOST/",
        "https://localhost./",
        "https://api.localhost/",
        "https://metadata.google.internal/",
        "https://2130706433/",
        "https://0x7f.1/",
        "https://127.1/",
        "https://[::ffff:127.0.0.1]/",
        "https://[::ffff:a9fe:a9fe]/",
        "HTTPS://10.0.0.8/",
        "https:/\\127.0.0.1/",
        "https://nocturne.example@127.0.0.1/",
        long.as_str(),
    ] {
        assert!(check(bad).is_err(), "{bad:?}");
    }
}
