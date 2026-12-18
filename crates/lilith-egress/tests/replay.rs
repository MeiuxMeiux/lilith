//! Replay mode, fully offline: recorded fixtures in tests/fixtures drive redirects,
//! size caps and the ledger hook. Record writes new files into a temp dir only.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use lilith_egress::replay::{load, save};
use lilith_egress::{
    Capability, Egress, EgressError, Ledger, LedgerRefusal, Registry, Request, Reservation,
    Response,
};

#[derive(Debug, Default)]
struct Book(Mutex<Vec<String>>);

impl Ledger for Book {
    fn reserve(&self, cap: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        self.0
            .lock()
            .expect("lock")
            .push(format!("reserve {cap} {cents}"));
        Ok(Reservation {
            id: "r1".into(),
            cents,
        })
    }
    fn settle(&self, r: Reservation, sent: bool) {
        self.0
            .lock()
            .expect("lock")
            .push(format!("settle {} {sent}", r.id));
    }
}

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn egress(book: Arc<Book>) -> Egress {
    let hosts = ["api.nocturne.example", "cdn.nocturne.example"];
    let reg = Registry::new()
        .with(Capability::new("mail", &hosts))
        .with(Capability::new("tiny", &hosts).max_bytes(8))
        .with(Capability::new("art", &hosts).paid(4));
    Egress::replay(reg, book, dir())
}

async fn get(cap: &str, url: &str) -> Result<Response, EgressError> {
    egress(Arc::default()).send(Request::get(cap, url)).await
}

#[tokio::test]
async fn replays_a_recorded_response() {
    let r = get("mail", "https://api.nocturne.example/v1/status")
        .await
        .expect("replay");
    assert_eq!(r.status, 200);
    assert_eq!(r.header("Content-Type"), Some("application/json"));
    assert_eq!(r.body, b"{\"product\":\"Nocturne\",\"ok\":true}\n");
}

#[tokio::test]
async fn follows_on_list_redirect() {
    let r = get("mail", "https://api.nocturne.example/v1/moved")
        .await
        .expect("redirect");
    assert_eq!(r.url, "https://cdn.nocturne.example/v1/status");
    assert_eq!(r.status, 200);
}

#[tokio::test]
async fn off_list_redirect_refused() {
    let err = get("mail", "https://api.nocturne.example/v1/escape")
        .await
        .expect_err("off-list");
    assert!(
        matches!(&err, EgressError::OffList { host, .. } if host == "elsewhere.example"),
        "{err}"
    );
}

#[tokio::test]
async fn redirect_to_loopback_refused() {
    let err = get("mail", "https://api.nocturne.example/v1/loop")
        .await
        .expect_err("loopback");
    assert!(matches!(err, EgressError::Blocked(_)), "{err}");
}

#[tokio::test]
async fn redirect_chain_capped_at_three() {
    let err = get("mail", "https://api.nocturne.example/hop/0")
        .await
        .expect_err("too many");
    assert!(matches!(err, EgressError::TooManyRedirects(3)), "{err}");
}

#[tokio::test]
async fn size_cap_and_missing_fixture() {
    let err = get("tiny", "https://api.nocturne.example/v1/status")
        .await
        .expect_err("cap");
    assert!(matches!(err, EgressError::TooLarge(8)), "{err}");
    let err = get("mail", "https://api.nocturne.example/never")
        .await
        .expect_err("none");
    assert!(matches!(err, EgressError::NoFixture(_)), "{err}");
}

#[tokio::test]
async fn paid_call_reserves_then_settles() {
    let book = Arc::new(Book::default());
    let e = egress(book.clone());
    e.send(Request::get(
        "art",
        "https://api.nocturne.example/v1/status",
    ))
    .await
    .expect("replay");
    assert_eq!(
        *book.0.lock().expect("lock"),
        ["reserve art 4", "settle r1 false"]
    );
}

#[test]
fn record_writes_new_file_and_never_overwrites() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let resp = Response {
        status: 201,
        url: "https://api.nocturne.example/v1/new?q=1".into(),
        headers: vec![("x-nocturne".into(), "yes".into())],
        body: b"made\n\nwith blank".to_vec(),
    };
    save(tmp.path(), "POST", &resp).expect("save");
    assert!(matches!(
        save(tmp.path(), "POST", &resp),
        Err(EgressError::Fixture(_))
    ));
    assert_eq!(
        load(tmp.path(), "POST", &resp.url, 1024).expect("load"),
        resp
    );
}
