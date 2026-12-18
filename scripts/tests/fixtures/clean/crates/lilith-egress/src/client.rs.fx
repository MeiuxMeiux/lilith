//! egress may build the client (allowed: this is the choke point).
pub fn client() -> reqwest::Client {
    reqwest::Client::builder().build().expect("client")
}
