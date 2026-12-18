//! NIGHT-LILITH-05 kit: the seeded site (every compiled plugin on, funnels fixture, one
//! pending list subscriber, one curtain preview link, one published page) and the
//! store snapshot: per table, its row count and the values of its status-like columns.

use std::collections::BTreeMap;

use lilith_plugin_mail::lists::{Lists, Source, Subscribed, VaultSealer};
use lilithd::wire::now_ms;

use crate::rig::{parse, Rig};

/// Fixture tokens the open paths are filled with.
pub struct Seeds {
    /// The pending subscriber's opt-in token.
    pub optin: String,
    /// The preview link's door path (`/p/curtain/enter/<token>`).
    pub door: String,
}

/// One pending subscriber on list `launch` and one preview link; the rig's page tree
/// gains a published `about` page.
pub async fn seed(r: &Rig) -> Seeds {
    let (plugins, host) = r.booted.wiring.get().unwrap();
    let scoped = plugins.scoped("mail", host).unwrap();
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).unwrap();
    let from = (Source::Form, None);
    let s = Lists::new(&sealer).subscribe(&ctx, "launch", "dusk@example.test", from, now_ms());
    let Subscribed::Pending { token: optin, .. } = s.unwrap() else {
        panic!("pending subscriber")
    };
    drop(ctx);
    let owner = r.step_up(&r.owner());
    let mint = Some(r#"{"label": "Nocturne press", "hours": 24}"#);
    let links = "/p/curtain/admin/links";
    let (code, _, body) = r.call("POST", links, Some(&owner), true, mint).await;
    assert_eq!(code, 200, "preview link: {body}");
    let door = parse(&body)["path"].as_str().unwrap().to_string();
    let blocks = r#"[{"kind": "heading", "level": 2, "text": "About Nocturne"}]"#;
    publish(r, blocks);
    Seeds { optin, door }
}

fn publish(r: &Rig, blocks: &str) {
    use lilith_plugin_content::{Kind, Revisions, Tree};
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = std::sync::Arc::new(now_ms);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, "about", "About").unwrap().id;
    let blocks: Vec<serde_json::Value> = serde_json::from_str(blocks).unwrap();
    let rev = Revisions::new(store, clock);
    rev.save(&id, &blocks, "owner").unwrap();
    tree.publish(&id).unwrap();
}

/// A column whose value is a row's state (moved by confirm, use, revoke, send...).
fn statusy(col: &str) -> bool {
    let c = col.to_ascii_lowercase();
    c == "status" || c == "state" || c.ends_with("_status") || c.ends_with("_state")
}

/// table -> "count|status values" for every table in the product store.
pub fn snapshot(r: &Rig) -> BTreeMap<String, String> {
    r.booted
        .state
        .store
        .read(|c| {
            let q = "SELECT name FROM sqlite_master WHERE type = 'table' \
                     AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY name";
            let mut out = BTreeMap::new();
            for (t,) in c.all::<(String,)>(q, ())? {
                let q = format!("SELECT name FROM pragma_table_info('{t}')");
                let all = c.all::<(String,)>(&q, ())?.into_iter().map(|x| x.0);
                let cols: Vec<String> = all.filter(|n| statusy(n)).collect();
                let vals = if cols.is_empty() {
                    "''".to_string()
                } else {
                    let each: Vec<String> =
                        cols.iter().map(|n| format!("quote(\"{n}\")")).collect();
                    format!("COALESCE(group_concat({}, ';'), '')", each.join("||','||"))
                };
                let q = format!("SELECT COUNT(*), {vals} FROM \"{t}\"");
                let (n, v): (i64, String) = c.one(&q, ())?;
                out.insert(t, format!("{n}|{v}"));
            }
            Ok(out)
        })
        .unwrap()
}
