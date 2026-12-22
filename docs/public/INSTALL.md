# Install

## How a product links lilith

`lilith new` writes Cargo dependencies on the lilith libraries (`lilith-kernel`,
`lilith-sdk`, and for servers `lilithd` plus the content plugin). There are two modes.

**Path mode (default while lilith is unpublished).** Each dependency is a `path` to the
lilith checkout the `lilith` binary was built from, or the one given with
`--lilith-path <checkout>`. The path is relative when the product and the checkout share a
parent folder, absolute otherwise. The checkout's `Cargo.lock` is copied in so offline
builds resolve the same versions.

```
lilith new nocturne --profile site
lilith new nocturne --profile site --lilith-path ../lilith
```

**Git mode.** Each dependency is `git = <url>, tag = <tag>`; no local path is written into
any manifest and no lock is copied (Cargo resolves one on the first build).

```
lilith new nocturne --profile site --lilith-git https://<host>/<org>/lilith.git --lilith-tag v0.1.0-beta
```

Rules: `--lilith-git` and `--lilith-tag` go together and never with `--lilith-path`; the URL
is `https://`, `ssh://` or `file://`; the tag matches `[A-Za-z0-9][A-Za-z0-9._+-]*`. Anything
else is a usage error (exit 2) and nothing is written.

Pick git mode for a product that builds on another machine or in CI; path mode for working
on lilith and a product side by side.

## Run an instance

One instance is one `lilithd` process, one `lilith.toml` and one data directory.

1. **Build** the server and the CLI: `cargo build --release -p lilithd -p lilith-cli`
   (binaries in `target/release/`).
2. **Configure.** A minimal `lilith.toml`:

   ```toml
   name = "Nocturne"
   slug = "nocturne"
   domain = "nocturne.example"   # the https origin passkeys are bound to
   data_dir = "data"             # relative to this file; made 0700 on first boot
   ```

   The loader refuses secret-looking environment variables: keys never go in the config
   or the environment. They are entered in the admin panel after a passkey sign-in.
3. **First boot.** `lilithd --config lilith.toml --listen 127.0.0.1:8787`. It creates the
   data dir (`db/`, `logs/`, `backups/`, `media/`, `tmp/`, all 0700), runs every migration
   (a fresh database takes no snapshot) and prints a one-time setup link, valid 30 minutes.
   Open it and register the owner's passkey. Put a TLS-terminating proxy in front and list
   it in `trusted_proxies`.
4. **Check.** `curl -s http://127.0.0.1:8787/health` answers `ok`.
   `lilith doctor prod --config lilith.toml` lists what production still lacks (https
   origin, data dir mode, a backup younger than 26 hours, a green drill, the audit chain,
   updater key, no secret-looking environment, disk headroom); each FAIL row prints its fix.
   Plugins listed in `plugins = [...]` start off; switch each on in Admin > Plugins.
5. **Back it up** before anything else: [BACKUP.md](BACKUP.md). Upgrades:
   [UPGRADE.md](UPGRADE.md). What protects what: [SECURITY-MODEL.md](SECURITY-MODEL.md).

To run it as a service, `lilith deploy preflight|ship|back|prove --root <deploy root>`
keeps every release in `releases/<id>/`, switches a `current` symlink atomically, and
switches back by itself when the health check fails.

## Installers: what was run

The release files are unsigned: Windows SmartScreen and macOS Gatekeeper warn. Check each file against
its `.sha256` first. Windows installs per user, without admin rights.

| 0.2.1 file | Run on | Result |
|---|---|---|
| Windows setup.exe | Windows 11, 2026-12-22, by script (`just win-smoke`) | Installs, starts the server, restarts it after a crash, stops it when the app is closed, uninstalls. Two faults: it does not start by itself at sign-in, and if the app is killed (Task Manager) the server keeps running: end `lilithd.exe` too |
| Linux deb | Ubuntu 24.04, 2026-12-22 | **Does not start:** the server needs glibc 2.43 or newer (check yours: `ldd --version`). On an older system build from source |
| Linux AppImage | Ubuntu 24.04, 2026-12-22 (unpacked, server only) | Same fault as the deb |
| macOS dmg | not run | |
