# Contributing

Thank you for helping. This page gets you from a fresh clone to a tested change in about
15 minutes. Questions are welcome in Discussions; bugs and ideas go in issues.

## The first 15 minutes
1. Prerequisites:
   - Linux or macOS. On Windows, use WSL2 (the recipes run in bash).
   - Rust through [rustup](https://rustup.rs); the pinned toolchain in `rust-toolchain.toml`
     installs itself on the first build.
   - [`just`](https://github.com/casey/just) (`cargo install just`).
   - Node 22 and npm, only if you touch `ui/`.
2. Clone and build:
   ```
   git clone <this repo> lilith && cd lilith
   just build
   ```
3. Run the checks you will run before every pull request:
   ```
   just lint                  # rustfmt check + clippy, warnings are errors
   just check                 # house guards: no-wipe scan, file sizes, CI trigger gate
   just test-q -p lilith-kernel   # one crate's tests, one line when green
   just ui-test-q             # only if you touched ui/
   ```
   Every recipe works offline and needs no account, key or server. `just` alone lists them.

## Pick something to work on
- Issues labelled `good first issue` are small, self-contained and name the files and the test
  that proves them. Comment on the issue so nobody else starts the same one.
- For anything bigger, open an issue (Idea) first so we can agree on the shape before you code.

## Where things live
- `crates/`: the engine (kernel, store, auth, vault, egress, skin, sdk, cli).
- `apps/lilithd`: the server; `apps/client`: the Tauri 2 desktop client.
- `plugins/<name>`: one crate per plugin, with `plugin.toml`, `migrations/`, `src/`, `tests/`.
  To add one, copy the shape of a small plugin such as `plugins/changelog`: tables start with
  the plugin's name, migrations only add, routes mount under `/p/<name>`, disabled means inert.
  The plugin interface is `crates/lilith-sdk`.
- `ui/kit` (`li-*` components and design tokens), `ui/admin/*` (admin panels),
  `ui/site-islands` (public page islands). Public guides: `docs/public/`.

## House rules that matter here
- No wipes, ever: no code, test, migration or script may drop, truncate or replace a database,
  logs or data directory. Migrations only add. Restores write a new file.
- Tests use in-memory stores or temp dirs only, and recorded fixtures instead of live network.
- UI uses `li-*` components only (no native select, checkbox or radio) and design tokens only
  (no raw colors, no inline script or style, no third-party origins).
- Code files stay at 150 lines or fewer.
- New Rust tests are modules in the crate's `it` test binary.
- Outbound HTTP goes through `lilith-egress` only.
- Fixtures use the fictional product "Nocturne". No real names, keys or hosts anywhere.

## Tests and "made to fail"
Every change comes with a test that fails without it. In the pull request, say how you saw it
fail: for example, revert your fix, run the test, watch it go red, restore the fix.

## Commits and pull requests
- One topic per pull request. Commit messages: a short summary line, then what changed and why
  in plain words.
- Fill in the pull request template: what and why, how it was tested, made to fail.
- Never commit secrets, keys, `.env` files or personal data.

## How review works
This repository is a release export: each release is one commit made from the maintainers'
working tree, so pull requests are not merged here directly.
1. Open the pull request here. It is reviewed in public.
2. When it is accepted, a maintainer applies it as a patch in the working tree, with your name
   kept as the commit author, and runs the full test gate.
3. It ships in the next release export, and the pull request is closed with a link to that
   release.

## License of contributions
Inbound = outbound: by opening a pull request you agree that your contribution is licensed under
the MIT license of this repository ([LICENSE](LICENSE)). No CLA and no DCO sign-off are needed.

Security problems never go in a public issue or pull request: see [SECURITY.md](SECURITY.md).
Everyone here follows the [Code of Conduct](CODE_OF_CONDUCT.md).
