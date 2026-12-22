# Lilith

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/MeiuxMeiux/lilith?include_prereleases)](https://github.com/MeiuxMeiux/lilith/releases)

Lilith is a launch pad. One command turns an idea into a complete product monorepo: a public
site, mail, a passkey-first admin panel with skins and plugins, and an optional Tauri 2 desktop
app. It is written in Rust, runs on your own machine, and is built for agents first, with humans
as equals. Default installs make no outbound call, and anything paid starts at a $0 cap.
This is the 0.2.2 beta.

## The five faces
| Face | Lives in | Served at |
|---|---|---|
| Splash / site | `crates/lilith-skin`, `apps/lilithd/src/site`, `ui/site-islands` | `/` |
| Client portal | portal islands in `ui/site-islands`, `crates/lilith-skin` | `/account`, `/p/<plugin>` |
| Admin portal | `ui/admin/*`, `apps/lilithd/src/admin*` | `/admin` |
| Installers | `apps/client`, `crates/lilith-update`, `plugins/releases` | `/downloads` |
| Design kit | `ui/kit` (`li-*` components, tokens), `skins/` | all of the above |

## Quick start (Linux)
```
git clone <this repo> lilith && cd lilith
cargo build -p lilith-cli
cd .. && lilith/target/debug/lilith new nocturne --profile site --domain nocturne.example
cd nocturne && cargo build -p nocturne-server
./target/debug/nocturne-server seed
./target/debug/nocturne-server --dev --listen 127.0.0.1:8787
```
The server prints a one-time `http://localhost:8787/admin/setup#...` link: open it, register a
passkey, and you are the owner. Today a generated product depends on this checkout by path,
so keep both folders side by side.

## In 0.2.2
- In: `lilith new` with six profiles (cli, daemon, server, site, desktop, full), the site, mail
  with double opt-in, 13 skins, 30 plugins, migrations that only add, restores that write a new
  file, a hash-chained audit log, a client portal home at `/account`, a tray app that runs and
  watches the server, and a first-run wizard.
- Installers: unsigned files for Linux (deb, AppImage), Windows (per user) and macOS (Apple
  Silicon) on the [releases page](https://github.com/MeiuxMeiux/lilith/releases), each with a
  `.sha256`. What was run on which system: [docs/public/INSTALL.md](docs/public/INSTALL.md).
- Not yet: OS signing, automatic updates (off until the publisher adds a key), signup funnels on
  by default. SVG uploads are refused, not sanitized.
- The desktop client (`apps/client`) builds on the `meiux-shell` crate, which ships here as source
  in `vendor/meiux-shell` (MIT OR Apache-2.0, pinned by `vendor/meiux-shell.lock`). Build it with
  `cargo build --locked` in `apps/client/src-tauri`; it sits outside the root workspace, which
  builds as is with `cargo build --workspace`.

## Contributing
New here? [CONTRIBUTING.md](CONTRIBUTING.md) takes you from clone to a tested change in about
15 minutes, offline, with no account or key. Issues labelled `good first issue` are small and
name the files and the test to add.

## Community
- Questions and ideas: [Discussions](https://github.com/MeiuxMeiux/lilith/discussions).
- Bugs and feature requests: [issues](https://github.com/MeiuxMeiux/lilith/issues) (templates included).
- Security problems: privately, see [SECURITY.md](SECURITY.md).
- Everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## License
MIT, see [LICENSE](LICENSE). Code that `lilith new` generates is yours: it carries no license
header and you may license it however you like. The name "Lilith", the mark and all art are not
covered by the code license.

See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md) and [AGENTS.md](AGENTS.md).
