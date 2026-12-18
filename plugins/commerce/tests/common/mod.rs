//! Test rig: a temp-file store migrated through lilith-store's runner (the host's path),
//! a hand-advanced clock and a small "Nocturne" catalog.
#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use lilith_pay::{rules, Currency, Money};
use lilith_plugin_commerce::{
    Commerce, CommercePlugin, Config, MemberEmails, Options, ProductRev, VariantRev, PLUGIN,
};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

/// 2026-11-21T10:00:00Z.
pub const NOW: u64 = 1_795_219_200_000 + 10 * 3_600_000;
pub const TTL: u64 = 60_000;
pub const CART_TTL: u64 = 3_600_000;

pub mod shop;

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub shop: Commerce,
    pub clock: Arc<AtomicU64>,
}

impl Rig {
    pub fn advance(&self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
}

/// The host's member email port, as lilithd builds it: a read of `member_profiles` on
/// the raw store (the plugin's walled handle can never reach it). No table = `None`.
pub struct Profiles(pub Store);

impl MemberEmails for Profiles {
    fn email(&self, member: &str) -> Option<String> {
        let q = "SELECT email FROM member_profiles WHERE user_id = ?1";
        let row = self.0.read(|t| t.opt::<(Option<String>,)>(q, [member]));
        row.ok().flatten().and_then(|(e,)| e)
    }
}

/// The shop's walled handle, built the host's way (prefix fixed here, not by commerce).
pub fn walled(store: &Store) -> PluginStore {
    PluginStore::new(store.clone(), "commerce_").unwrap()
}

pub fn rig() -> Rig {
    rig_with(None)
}

/// [`rig`] with a host audit sink installed on the shop's store handle.
pub fn rig_with(audit: Option<AuditSink>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("commerce.sqlite3");
    let ms: Vec<Migration> = CommercePlugin
        .migrations()
        .iter()
        .map(|m| Migration::new(PLUGIN, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let clock = Arc::new(AtomicU64::new(NOW));
    let c = clock.clone();
    let cfg = Config {
        reservation_ttl_ms: TTL,
        cart_ttl_ms: CART_TTL,
    };
    let handle = match audit {
        Some(sink) => walled(&store).with_audit(sink),
        None => walled(&store),
    };
    let shop = Commerce::with_clock(handle, cfg, Arc::new(move || c.load(Ordering::SeqCst)))
        .with_members(Arc::new(Profiles(store.clone())));
    Rig {
        dir,
        store,
        shop,
        clock,
    }
}

pub fn prod(title: &str) -> ProductRev {
    ProductRev {
        title: title.into(),
        category: "apparel".into(),
        tax_group: "standard".into(),
        active: true,
    }
}

pub fn var(size: &str, cents: i64) -> VariantRev {
    let mut options = Options::new();
    options.insert("size".into(), size.into());
    VariantRev {
        options,
        price: Money(cents),
        active: true,
    }
}

/// A "Nocturne Tee" with one size-M variant at 2500 cents and `stock` units on hand.
pub fn tee(r: &Rig, stock: u32) -> (Ulid, Ulid) {
    let p = r
        .shop
        .add_product("nocturne-tee", &prod("Nocturne Tee"))
        .unwrap();
    let v = r.shop.add_variant(p, "NOC-TEE-M", &var("M", 2500)).unwrap();
    if stock > 0 {
        r.shop.receive(v, stock, "initial count").unwrap();
    }
    (p, v)
}

pub fn usd() -> Currency {
    Currency::parse("USD").unwrap()
}

pub fn buyer() -> rules::Buyer {
    rules::Buyer {
        id: Some("nocturne-ada".into()),
        region: "US".into(),
        ..Default::default()
    }
}

/// Place a draft with `qty` of `v` under empty rules.
pub fn placed(r: &Rig, v: Ulid, qty: u32) -> Ulid {
    let o = r.shop.create_order("nocturne-ada", usd()).unwrap();
    r.shop.set_line(o, v, qty).unwrap();
    r.shop
        .place(
            o,
            &rules::Rules::default(),
            &buyer(),
            &rules::History::default(),
        )
        .unwrap();
    o
}
