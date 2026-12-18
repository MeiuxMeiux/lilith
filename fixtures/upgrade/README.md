# Upgrade fixture: the v0.1.0-beta data dir

`beta-schema.sql` is the schema and boot seed of a data dir created by `lilithd` built at
tag `v0.1.0-beta` (066b1de), default features, with the 15 default plugins switched on.
`crates/lilith-cli/tests/upgrade_path.rs` loads it into a temp dir and upgrades it under
HEAD. No real database is involved: the source was a throwaway scratch instance.

How it was made (repeat for a newer tag; never point it at a live data dir):

1. `git archive v0.1.0-beta | tar -x -C <scratch>`; build there:
   `cargo build -p lilithd` with its own `CARGO_TARGET_DIR`.
2. In `<scratch>/run`: a `lilith.toml` with `name`, `slug`, `data_dir = "data"`; boot
   `lilithd --config lilith.toml --listen 127.0.0.1:<port>` with a clean env (PATH only),
   wait for `/health`, stop it.
3. Plugins migrate only once switched on: insert one `kernel_plugins` row per plugin
   (`id`, `enabled = 1`, `version`) into that scratch database, boot again, stop.
4. `python3 -I fixtures/upgrade/dump.py <scratch>/run/data fixtures/upgrade/beta-schema.sql "<tag line>"`.

Result at beta: 74 migrations in `_migrations`, 152 tables, 247 indexes, 133 triggers.
Left out on purpose: `setup_links`, `vault_keys`, `audit_log` (the test seeds audit rows).
