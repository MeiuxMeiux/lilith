//! `lilith doctor web <url>` (W4-06a/b): fetches one page through lilith-egress and
//! checks meta, headings, alt, images, security headers, dotfiles, sitemap, skin contrast
//! and page-weight budgets. Same `{id, status, detail, fix}` rows and envelope as
//! `lilith doctor` (schema doctor@3): any fail exits 5, warn-only exits 0.

mod budget;
mod contrast;
mod disk;
pub(crate) mod fetch;
pub(crate) mod headers;
mod html;
mod images;
mod lighthouse;
mod lighthouse_opts;
mod lighthouse_run;
mod meta;
mod structure;

use crate::contract::{cmds::take_json, emit, Exit, Fail};
use crate::doctor::{result, Check};
use std::path::PathBuf;
use std::process::ExitCode;
use url::Url;

pub const USAGE: &str =
    "lilith doctor web <https-url> [--skin F] [--budget F] [--ratchet F [--ratchet-write]] [--json]";

#[derive(Debug, Default)]
pub struct Opts {
    pub url: String,
    pub skin: Option<PathBuf>,
    pub budget: Option<PathBuf>,
    pub ratchet: Option<PathBuf>,
    pub ratchet_write: bool,
}

fn usage(msg: impl Into<String>) -> Fail {
    Fail::new(Exit::Usage, msg).instruct(USAGE)
}

pub fn parse(rest: &[String]) -> Result<(Opts, Url), Fail> {
    let mut o = Opts::default();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut val = |slot: &mut Option<PathBuf>| match it.next() {
            Some(v) => {
                *slot = Some(PathBuf::from(v));
                Ok(())
            }
            None => Err(usage(format!("{a} needs a file"))),
        };
        match a.as_str() {
            "--skin" => val(&mut o.skin)?,
            "--budget" => val(&mut o.budget)?,
            "--ratchet" => val(&mut o.ratchet)?,
            "--ratchet-write" => o.ratchet_write = true,
            s if o.url.is_empty() && !s.starts_with("--") => o.url = s.into(),
            _ => return Err(usage(format!("unexpected {a:?}"))),
        }
    }
    if o.url.is_empty() {
        return Err(usage("missing <https-url>"));
    }
    if o.ratchet_write && o.ratchet.is_none() {
        return Err(usage("--ratchet-write needs --ratchet F"));
    }
    let url = Url::parse(&o.url).map_err(|e| usage(format!("bad url {:?}: {e}", o.url)))?;
    if url.scheme() != "https" || url.host_str().is_none() {
        return Err(usage(format!(
            "{:?}: egress fetches https:// hosts only",
            o.url
        )));
    }
    Ok((o, url))
}

pub fn run(f: &fetch::Fetcher, o: &Opts, url: &Url) -> Vec<Check> {
    let page = match f.get(url) {
        Ok(r) if r.status == 200 => r,
        Ok(r) => {
            return vec![Check::fail(
                "fetch",
                format!("{url} answered {}", r.status),
                "make the page answer 200 (redirects: max 3, same host or its www twin)",
            )]
        }
        Err(e) => {
            return vec![Check::fail(
                "fetch",
                format!("{url}: {e}"),
                "check the url is public https and reachable",
            )]
        }
    };
    let html = String::from_utf8_lossy(&page.body).into_owned();
    let mut out = vec![Check::pass(
        "fetch",
        format!("{url} 200, {} bytes", page.body.len()),
    )];
    out.extend(meta::meta(&html));
    out.push(structure::headings(&html));
    out.push(structure::alt(&html));
    let (img, seen) = images::images(f, url, &html);
    out.push(img);
    out.extend(headers::headers(&page));
    out.extend(headers::dotfiles(f, url));
    out.push(structure::sitemap(f, url));
    out.push(contrast::contrast(o.skin.as_deref()));
    let stats = budget::Stats {
        page_bytes: page.body.len() as u64 + seen.image_bytes,
        images: seen.images,
    };
    out.push(budget::budgets(stats, o.budget.as_deref()));
    out.push(budget::ratchet(
        stats,
        url.as_str(),
        o.ratchet.as_deref(),
        o.ratchet_write,
    ));
    out
}

/// `args` are the words after `lilith doctor web`.
pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    if rest.iter().any(|a| a == "--lighthouse") {
        return lighthouse::main(json, &rest);
    }
    let r = parse(&rest).and_then(|(o, url)| {
        let f = fetch::Fetcher::from_env()
            .map_err(|e| Fail::new(Exit::Internal, format!("runtime: {e}")))?;
        result(&run(&f, &o, &url))
    });
    emit("doctor", json, r, super::human::print)
}
