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

# HEARTH-05 tray smoke (Xvfb, scratch HOME): the debug desktop app with lilithd beside it starts lilithd, kill -9 -> a new lilithd, TERM on the app leaves none; SKIP (3) without the binaries (cargo build in apps/client/src-tauri + -p lilithd)
hearth-smoke *app:
    e2e/client/hearth-smoke.sh {{app}}

# HEARTH-11a deb user mode: the shipped systemd user unit (apps/client/linux/lilithd.service) run as written in a scratch HOME, no root -> setup link, wizard page + admin shell 200, loopback only, TERM exit 0; SKIP (3) without target/debug/lilithd or the admin dist
unit-smoke *unit:
    e2e/client/unit-smoke.sh {{unit}}

# HEARTH-11 the built packages boot to the wizard: unpack target/dist's .deb and .AppImage (no root, no install) and run unit-smoke against the packaged lilithd, ui/ and (deb) user unit; SKIP (3) without `just dist linux`
pkg-smoke which="all":
    e2e/client/pkg-smoke.sh {{which}}

# LILITH-R3-02 Windows installer smoke by WSL interop (no admin): .sha256, silent per-user install in a scratch folder, tray app + lilithd up, Run key, kill -> restart, quit, uninstall, nothing left; REFUSES (2) when a Lilith is already there; SKIP (3) off WSL
win-smoke exe *args:
    e2e/client/smoke-win.sh {{exe}} {{args}}

# LILITH-R3-07 check a signed release folder with public keys only: manifest.json.sig by a key in apps/client/release-keys.pub (or the given file), every installer present with its size and sha256; exit 1 on anything else
release-verify dir *keys:
    scripts/release-verify.sh {{dir}} {{keys}}
