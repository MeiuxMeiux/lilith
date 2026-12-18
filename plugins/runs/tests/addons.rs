//! Add-ons: flat and zone pricing frozen on the seat, a per-run cap.

mod common;

use common::*;
use lilith_plugin_runs::addons::{Addon, Pick};
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

fn ask(dep: &str) -> Ask {
    Ask {
        dependent: dep.into(),
        ..Ask::default()
    }
}

#[test]
fn addons_flat_and_zone_with_a_cap() {
    let g = rig();
    let run = g.open_run();
    let flat =
        g.r.add_addon(&Addon {
            name: "Nocturne snack".into(),
            mode: "flat".into(),
            cents: 300,
            cap: None,
            zones: vec![],
        })
        .unwrap();
    let door = Addon {
        name: "Door pickup".into(),
        mode: "zone".into(),
        cents: 0,
        cap: Some(1),
        zones: vec![("north".into(), 2000), ("far".into(), 3500)],
    };
    let door = g.r.add_addon(&door).unwrap();
    let picks = vec![
        Pick {
            addon: flat,
            zone: None,
        },
        Pick {
            addon: door.clone(),
            zone: Some("far".into()),
        },
    ];
    let s =
        g.r.hold(
            &run,
            "a",
            &Ask {
                addons: picks,
                ..ask("a-kid1")
            },
        )
        .unwrap();
    assert_eq!((s.addons_cents, s.total_cents), (3800, 13800));
    let again = vec![Pick {
        addon: door,
        zone: Some("north".into()),
    }];
    assert!(matches!(
        g.r.hold(
            &run,
            "b",
            &Ask {
                addons: again,
                ..ask("b-kid1")
            }
        ),
        Err(Error::AddonFull)
    ));
}
