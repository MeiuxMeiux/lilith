//! SEC-E6 in replay mode: every redirect hop of a paid capability is its own ledger
//! unit. Fixtures are written into a temp dir with `replay::save` (offline only).

use std::path::Path;
use std::sync::{Arc, Mutex};

use lilith_egress::replay::save;
use lilith_egress::{
    Capability, Egress, EgressError, Ledger, LedgerRefusal, Registry, Request, Reservation,
    Response,
};

/// Grants the first `allow` reservations, then refuses; logs every call.
#[derive(Debug)]
struct Book(usize, Mutex<Vec<String>>);

impl Ledger for Book {
    fn reserve(&self, cap: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        let mut log = self.1.lock().expect("lock");
        let n = log.iter().filter(|l| l.starts_with("reserve")).count();
        if n >= self.0 {
            log.push("refused".into());
            return Err(LedgerRefusal(format!("{cap}: cap reached")));
        }
        log.push(format!("reserve {cap} {cents}"));
        Ok(Reservation {
            id: format!("r{n}"),
            cents,
        })
    }
    fn settle(&self, r: Reservation, sent: bool) {
        self.1
            .lock()
            .expect("lock")
            .push(format!("settle {} {sent}", r.id));
    }
}

const BASE: &str = "https://api.nocturne.example";

fn fixtures(dir: &Path) {
    for (path, status, loc) in [
        ("/p/0", 302, Some("/p/1")),
        ("/p/1", 308, Some("/p/2")),
        ("/p/2", 200, None),
    ] {
        let resp = Response {
            status,
            url: format!("{BASE}{path}"),
            headers: loc
                .map(|l| ("location".into(), l.into()))
                .into_iter()
                .collect(),
            body: b"ok".to_vec(),
        };
        save(dir, "GET", &resp).expect("save");
    }
}

async fn run(cap: &str, allow: usize) -> (Result<Response, EgressError>, Vec<String>) {
    let tmp = tempfile::tempdir().expect("tempdir");
    fixtures(tmp.path());
    let hosts = ["api.nocturne.example"];
    let reg = Registry::new()
        .with(Capability::new("art", &hosts).paid(4))
        .with(Capability::new("mail", &hosts));
    let book = Arc::new(Book(allow, Mutex::default()));
    let e = Egress::replay(reg, book.clone(), tmp.path().to_path_buf());
    let out = e.send(Request::get(cap, &format!("{BASE}/p/0"))).await;
    let log = book.1.lock().expect("lock").clone();
    (out, log)
}

#[tokio::test]
async fn two_redirects_reserve_three_and_settle_three() {
    let (out, log) = run("art", 9).await;
    let r = out.expect("chain");
    assert_eq!(
        (r.status, r.url.as_str()),
        (200, "https://api.nocturne.example/p/2")
    );
    // replay never reaches the network, so each hop settles sent=false
    let want = [
        "reserve art 4",
        "settle r0 false",
        "reserve art 4",
        "settle r1 false",
    ];
    assert_eq!(
        log,
        [&want[..], &["reserve art 4", "settle r2 false"]].concat()
    );
}

#[tokio::test]
async fn refusal_on_hop_two_stops_the_chain() {
    let (out, log) = run("art", 1).await;
    assert!(matches!(out, Err(EgressError::Ledger(_))), "{out:?}");
    assert_eq!(log, ["reserve art 4", "settle r0 false", "refused"]);
}

#[tokio::test]
async fn free_capability_unchanged() {
    let (out, log) = run("mail", 0).await;
    assert_eq!(out.expect("chain").status, 200);
    assert!(log.is_empty());
}
