# Contributing

Thank you for helping. Read this first: this repository is a release export. Each release is
one commit made from the maintainers' working tree, so pull requests are not merged here.

## How a pull request lands
1. Open the pull request here. It is reviewed in public.
2. When it is accepted, a maintainer applies it as a patch in the working tree, with your name
   kept as the commit author, and runs the full test gate.
3. It ships in the next release export, and the pull request is closed with a link to that
   release.

## House rules that matter here
- No wipes, ever: no code, test, migration or script may drop, truncate or replace a database,
  logs or data directory. Migrations only add. Restores write a new file.
- Tests use in-memory stores or temp dirs only, and recorded fixtures instead of live network.
- UI uses `li-*` components only (no native select, checkbox or radio) and design tokens only
  (no raw colors, no inline script or style, no third-party origins).
- Code files stay at 150 lines or fewer.
- New Rust tests are modules in the crate's `it` test binary.
- Outbound HTTP goes through `lilith-egress` only.
- Fixtures use the fictional product "Nocturne".

Before you open the pull request, run `just lint`, `just check` and the tests of the crates you
touched (`just test-q -p <crate>`).
