# AGENTS.md: quick start for agents

1. `just --list` first; prefer a recipe over ad-hoc shell.
2. Before you call work done: `just lint`, `just check`, and the tests of the crates you touched.
3. Follow CONTRIBUTING.md: no wipes, tests in temp dirs, `li-*` components and tokens only,
   code files at 150 lines or fewer, outbound HTTP only through `lilith-egress`.
4. Never put a key, token or password in a file, env var, log, fixture or commit. Secrets enter
   only through the admin panel after passkey sign-in.
5. Fixtures use the fictional product "Nocturne".
