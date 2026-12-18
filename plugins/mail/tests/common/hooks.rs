//! Hook helpers: one secret per Fx, call a hook through `hooks::handle`, read suppressions.

use mail::hooks::{self, secret, Call, Kind, Reply};

use super::{Fx, NOW};

/// Generate this Fx's secret and run one hook call with it.
pub fn hook(fx: &Fx, kind: Kind, body: &str) -> Reply {
    let s = match secret::create(&fx.ctx(), NOW).unwrap() {
        Some(s) => s,
        None => panic!("one hook per Fx in these tests"),
    };
    let call = Call {
        secret: s,
        kind,
        body: body.as_bytes().to_vec(),
    };
    hooks::handle(&fx.ctx(), &fx.sealer, &call, NOW)
}

/// (opened address, active, reason) per row; the address is stored only sealed.
pub fn suppressions(fx: &Fx) -> Vec<(String, i64, String)> {
    use mail::lists::Sealer;
    let q = "SELECT addr_sealed, active, reason FROM mail_suppressions ORDER BY id";
    let rows: Vec<(Vec<u8>, i64, String)> = fx.store.read(|c| c.all(q, [])).unwrap();
    let open = |ct: &[u8]| String::from_utf8(fx.sealer.open(ct).unwrap()).unwrap();
    rows.into_iter()
        .map(|(ct, a, r)| (open(&ct), a, r))
        .collect()
}
