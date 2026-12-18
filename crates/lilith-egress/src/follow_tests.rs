//! Per-hop reservation with a fake transport that reports `sent = true` (live-like),
//! so "settled committed" is observable without any network.

use std::sync::Mutex;

use super::*;
use crate::ledger::LedgerRefusal;
use crate::policy::Capability;

/// Serves `/a -> /b -> /c (200)` and logs every hop that actually left.
#[derive(Default)]
struct Fake(Mutex<Vec<String>>);

impl Hop for Fake {
    async fn hop(
        &self,
        _cap: &Capability,
        _req: &Request,
        url: &Url,
        _left: std::time::Duration,
        sent: &mut bool,
    ) -> Result<Response, EgressError> {
        *sent = true;
        self.0.lock().expect("lock").push(url.path().to_string());
        let (status, headers) = match url.path() {
            "/a" => (302, vec![("location".into(), "/b".into())]),
            "/b" => (307, vec![("location".into(), "/c".into())]),
            _ => (200, vec![]),
        };
        Ok(Response {
            status,
            url: url.to_string(),
            headers,
            body: b"ok".to_vec(),
        })
    }
}

/// Grants the first `allow` reservations, then refuses; logs every call.
#[derive(Debug)]
struct Book {
    allow: usize,
    log: Mutex<Vec<String>>,
}

impl Ledger for Book {
    fn reserve(&self, cap: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        let mut log = self.log.lock().expect("lock");
        let n = log.iter().filter(|l| l.starts_with("reserve")).count();
        if n >= self.allow {
            log.push(format!("refused {cap}"));
            return Err(LedgerRefusal("cap reached".into()));
        }
        log.push(format!("reserve {cap} {cents} r{n}"));
        Ok(Reservation {
            id: format!("r{n}"),
            cents,
        })
    }
    fn settle(&self, r: Reservation, sent: bool) {
        self.log
            .lock()
            .expect("lock")
            .push(format!("settle {} {sent}", r.id));
    }
}

async fn run(cap: Capability, allow: usize) -> (Result<Response, EgressError>, Fake, Book) {
    let (fake, book) = (
        Fake::default(),
        Book {
            allow,
            log: Mutex::default(),
        },
    );
    let url = Url::parse("https://api.nocturne.example/a").expect("url");
    let req = Request::get(&cap.name, url.as_str());
    let out = follow(&fake, &book, &cap, req, url).await;
    (out, fake, book)
}

fn caps() -> (Capability, Capability) {
    let hosts = ["api.nocturne.example"];
    (
        Capability::new("art", &hosts).paid(4),
        Capability::new("mail", &hosts),
    )
}

#[tokio::test]
async fn every_paid_hop_reserves_and_settles_committed() {
    let (out, fake, book) = run(caps().0, 9).await;
    assert_eq!(out.expect("chain").status, 200);
    assert_eq!(*fake.0.lock().expect("lock"), ["/a", "/b", "/c"]);
    assert_eq!(
        *book.log.lock().expect("lock"),
        [
            "reserve art 4 r0",
            "settle r0 true",
            "reserve art 4 r1",
            "settle r1 true",
            "reserve art 4 r2",
            "settle r2 true",
        ]
    );
}

#[tokio::test]
async fn refused_hop_two_sends_nothing_and_hop_one_stays_committed() {
    let (out, fake, book) = run(caps().0, 1).await;
    assert!(matches!(out, Err(EgressError::Ledger(_))), "{out:?}");
    assert_eq!(*fake.0.lock().expect("lock"), ["/a"]);
    assert_eq!(
        *book.log.lock().expect("lock"),
        ["reserve art 4 r0", "settle r0 true", "refused art"]
    );
}

#[tokio::test]
async fn free_capability_never_touches_the_ledger() {
    let (out, fake, book) = run(caps().1, 0).await;
    assert_eq!(out.expect("chain").status, 200);
    assert_eq!(fake.0.lock().expect("lock").len(), 3);
    assert!(book.log.lock().expect("lock").is_empty());
}
