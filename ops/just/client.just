# desktop client: vendored meiux-shell, apps/client, Hermes updater, li-viz vendor (imported by the root justfile; uses its cargo/jobs vars)
# W6-01 apps/client (Tauri 2 on the vendored meiux-shell; own workspace + Cargo.lock): fmt check, check, tests (scratch profiles), clippy -D warnings
client:
    cd apps/client/src-tauri && rustfmt --check --edition 2021 src/lib.rs src/main.rs
    cd apps/client/src-tauri && {{cargo}} check --locked {{jobs}}
    cd apps/client/src-tauri && {{cargo}} test --locked {{jobs}}
    cd apps/client/src-tauri && {{cargo}} clippy --locked --all-targets {{jobs}} -- -D warnings

# BETA-APP-03L client bundles, built locally, unsigned, offline: `just client-build linux` -> target/client-build/linux/{lilith.AppImage,lilith.deb,build.json} (script takes the nb slot; refuses < 10G free)
client-build target:
    scripts/client-build.sh {{target}}

# W6-02 Hermes: lilith-update (manifest verify: expiry, min_from, bad sig, wrong key, rollback; rollout; HEAD check on recorded fixtures), also without egress
hermes:
    {{cargo}} test --locked {{jobs}} -p lilith-update
    {{cargo}} check --locked {{jobs}} -p lilith-update --no-default-features

# W6-02 Hermes installer smoke: the desktop client stages a verified download in a scratch profile (TempDir)
hermes-smoke:
    cd apps/client/src-tauri && {{cargo}} test --locked {{jobs}} hermes

# W6-06 li-viz: vendor the Vizeiux lite tier at <ref> into vendor/vizeiux + vendor/vizeiux.lock (verify: scripts/vizeiux-verify.sh, in check)
vizeiux-pull ref:
    scripts/vizeiux-pull.sh {{ref}}

# BETA-APP-04 Linux desktop smoke: the built AppImage starts under Xvfb (prlimit --core=1, scratch HOME), window title seen, clean exit on TERM; SKIP (3) without an AppImage
client-smoke *app:
    e2e/client/smoke.sh {{app}}
