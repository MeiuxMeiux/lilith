# The monorepo map

Lilith is one repository with six faces. Each face has one entry recipe, so `just --list`
groups them; the entries are thin aliases over the recipes that already exist. Nothing moved:
the directories below are where the code has always lived.

| Face | Lives in | Entry | Served at |
|---|---|---|---|
| Splash / site | `crates/lilith-skin` (renderer), `apps/lilithd/src/site`, `ui/site-islands`, a product's `site/` pages | `just splash dev\|build\|check` | `/` |
| Client portal | portal islands in `ui/site-islands`, `crates/lilith-skin/src/render/portal.rs` | `just portal test\|check` | `/account`, `/p/<plugin>` member pages |
| Admin portal | `ui/admin/*` panels and the shell, `apps/lilithd/src/admin*` | `just admin build\|test` | `/admin` |
| Installers / binaries | `apps/client`, `scripts/client-build.sh`, `crates/lilith-update`, `plugins/releases` | `just installer build <target>\|smoke\|manifest` | `/downloads`, `/p/releases` |
| Docs | `docs/public/` (the only exported docs) | `just docs check` | the repository |
| Shared design kit | `ui/kit` (li-* components, tokens, motion), `skins/` | `just kit build\|test` | all of the above |

## What each entry runs

- `splash`: `dev` is `just beta-up` (a new local data dir on 127.0.0.1:8787), `build` is
  `just build`, `check` runs the renderer tests and the islands suite.
- `portal`: the portal render tests, and with `check` the islands they mount.
- `admin`: `build` is the admin bundle with its size budget, `test` runs every panel suite.
- `installer`: `build <target>` makes the unsigned local bundles, `smoke` starts the built
  AppImage headless, `manifest` runs the update-manifest verification suite. Signing and
  publishing are owner steps, never a recipe.
- `docs`: prose lint of every `docs/public/*.md` with the built `lilith` binary (SKIP when
  it is not built yet).
- `kit`: `build` is the ES bundle with its size budget, `test` the keyboard and ARIA suite.

An unknown action exits 2 with the usage line.

## Generated products

`lilith new` writes the same entry names into every product's justfile and the same table
into its README. A face the product does not carry (the portal and the kit ship inside
lilith) prints `SKIP <face> <action>: <reason>` and exits 0, so the same command works in
every repository.
