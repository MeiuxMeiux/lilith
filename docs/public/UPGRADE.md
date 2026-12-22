# Upgrade

How to move a running instance to a new `lilithd` binary, and how to go back. Examples use
the fictional product Nocturne with its data directory at `data/`.

## What an upgrade changes

- **Migrations only add.** New tables, columns, indexes and triggers; nothing is dropped,
  truncated or rewritten. The runner applies exactly the migrations the database lacks,
  in order, each recorded with a checksum.
- **A snapshot first.** Before it applies anything to an existing database, the runner
  copies it to `data/db/lilith.sqlite.<unix ms>.snapshot`. A fresh database takes none.
- **Drift stops the boot.** If an already-applied migration's text differs from the one in
  the new binary, the boot fails with a checksum error (CLI exit 5) and nothing is applied.
  Never edit an applied migration; ship a new one.
- **The audit chain is untouched.** Old rows keep their hashes; `lilith audit verify`
  passes before and after.

Tested hops, from a data directory with every default plugin on:

| From | To | Test |
|---|---|---|
| `v0.1.0-beta` | current tree | `crates/lilith-cli/tests/upgrade_path.rs` |
| `v0.2.1` | current tree, and one more migration on top | the same test; `just pkg-upgrade` boots both servers |

Each hop gains only the missing migrations, loses no table, column, index or trigger, takes a
snapshot when it changes anything, and its audit chain verifies. Fixture notes:
`fixtures/upgrade/README.md`.

## Steps, in order

1. **Read the release notes** for the new version: anything marked "operator step".
2. **Take a backup now** (Admin > Backups > **Run backup**, step-up asked) and wait for it to show
   `ok`. Optionally run a drill too. See [BACKUP.md](BACKUP.md).
3. **Check the chain:** `lilith audit verify --data data` must say intact. If it does not,
   stop and investigate before upgrading.
4. **Build or download** the new binary. For a signed download, verify it first
   ([RELEASING.md](RELEASING.md), "Verify a download").
5. **Preflight:** `lilith deploy preflight --root /srv/nocturne --bin ./lilithd`.
6. **Ship:** `lilith deploy ship --root /srv/nocturne --bin ./lilithd --health '<cmd>' --restart '<cmd>'`.
   The new binary goes into `releases/<id>/`, the `current` symlink switches atomically,
   the service restarts, and if the health command fails the old release is put back by
   itself.
7. **Prove:** `lilith deploy prove --root /srv/nocturne --pidfile <file>` checks the running
   process is the release `current` points at. Then `curl -s <origin>/health` (answers
   `ok`), `lilith audit verify --data data`, and `lilith doctor prod --config lilith.toml`.

Without the deploy verbs: stop the service, swap the binary (keep the old one), start it,
and run step 7's checks.

## Rollback

Rollback is **the previous binary plus the pre-upgrade backup**, never a down-migration.

1. **Binary:** `lilith deploy back --root /srv/nocturne --restart '<cmd>'` points `current`
   at the previous release. If the newer version changed the core tables, the old binary
   refuses to start ("migrated by a newer Lilith"): restore the data too (step 2). If it
   changed only a plugin's tables, the old binary starts and prints the same message for that
   plugin, which stays switched on: restore the data (step 2) or switch the plugin off. If
   the newer version applied no migration, the old binary boots as before.
2. **Data:** restore the backup from step 2 above into a **new** file (a drill does
   exactly this, or by hand, see [BACKUP.md](BACKUP.md) "Restore by hand"). Stop the
   service, rename the live database aside (never delete it), copy the restored file to
   `data/db/lilith.sqlite`, start the service. The runner snapshot from the upgrade boot
   (`*.snapshot`) is also a valid pre-upgrade copy.
3. **Check:** `/health`, `lilith audit verify`, and that the rows written after the backup
   are accounted for (they are in the renamed file).

Nothing in an upgrade or a rollback deletes a file: snapshots, renamed databases and old
releases stay until the owner removes them by hand.
