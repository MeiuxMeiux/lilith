//! BETA-PL-06: a manifest that still lists `[routes] unguarded` fails plugin load (no
//! silent gap behind a boot warning); the same route under `anansi` loads.

use std::sync::Arc;

use lilith_sdk::{MigrationSrc, Plugin};

use crate::plugins::{tests::load, Error};

const HEAD: &str = "id = \"nocturne-open\"\nname = \"Nocturne open\"\nversion = \"0.1.0\"\n\
    api = \"1.0\"\nkind = \"feature\"\ncapabilities = [\"http:routes\"]\n\
    [routes]\npublic = [\"POST /quote\"]\n";

struct Open(&'static str);

impl Plugin for Open {
    fn manifest(&self) -> &'static str {
        self.0
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        Vec::new()
    }
}

fn manifest(guard: &str) -> &'static str {
    Box::leak(format!("{HEAD}{guard} = [\"POST /quote\"]\n").into_boxed_str())
}

#[test]
fn a_non_empty_unguarded_fails_load() {
    let err = load(vec![Arc::new(Open(manifest("unguarded")))])
        .err()
        .expect("unguarded must refuse load");
    let Error::Sdk(lilith_sdk::Error::Invalid { plugin, reason }) = &err else {
        panic!("{err}")
    };
    assert_eq!(plugin, "nocturne-open");
    assert!(
        reason.contains("routes.unguarded") && reason.contains("POST /quote"),
        "{reason}"
    );
}

#[test]
fn the_same_route_under_anansi_loads() {
    for guard in ["anansi", "signed"] {
        assert!(
            load(vec![Arc::new(Open(manifest(guard)))]).is_ok(),
            "{guard}"
        );
    }
}
