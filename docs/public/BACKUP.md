# Backup and restore

What the backups plugin does, how to set it up, how to restore, and what a backup does
**not** hold. Examples use the fictional product Nocturne with its data directory `data/`.

## What a backup is

- An online SQLite snapshot of `data/db/lilith.sqlite` (the live database is not paused or
  touched), compressed with zstd and encrypted with `age` to the owner's public key.
- Stored as `data/backups/bucket/db/<run id>.zst.age`. Each attempt is a row in
  `backups_runs` (`ok` or `failed`); rows are never deleted. Retention is the bucket's job,
  not the code's: nothing in lilith deletes a backup.
- Runs once a day on its own (one job per UTC day, retried with backoff), or on demand.
- A nightly **drill** restores the newest good backup into a new folder
  `data/backups/drills/<drill id>/restored`, checks `PRAGMA integrity_check` and the table
  row counts recorded at backup time, and records `drill_ok` or `drill_failed`. A failure
  raises an alert. `lilith doctor prod` fails when the newest good backup is older than
  26 hours or the last drill is not green.

## Set up (once, owner)

1. **Turn the plugin on.** `backups` must be listed in `plugins = [...]` in `lilith.toml`
   (`lilith new` lists it), then switched on in Admin > Plugins (owner, step-up asked).
   Until then `lilith doctor prod` reports the backup and drill checks as failed.
2. On your own machine: `age-keygen -o nocturne-backup.key`. The file holds the secret
   identity (`AGE-SECRET-KEY-1...`); the `# public key: age1...` line is the recipient.
3. Keep that file offline, in two places (it is the only way to read your backups off
   this server).
4. Admin > Backups (owner only, step-up asked): paste the `AGE-SECRET-KEY-1...` line once.
   It is sealed in the vault; the panel then shows only the recipient and the last four
   characters (press **Save key**). Runs seal to the recipient; drills open with the
   sealed identity.
5. Press **Run backup**, then **Restore drill**. Both should show green.

## Off-box copies

The local bucket lives on the same disk as the database, so it does not survive losing
the machine. Copy `data/backups/bucket/` elsewhere yourself (it is ciphertext only), e.g.
a nightly `rsync` to another host. The server writes to this local bucket only; a remote
bucket target is not wired yet, so off-box copies are your job.

## Restore

A restore always writes a **new** file and never overwrites, moves or deletes the live
database.

**From a drill.** The newest drill's `data/backups/drills/<id>/restored` is already a
verified copy of the last good backup.

**By hand**, from any copy of the bucket and your identity file:

```sh
age -d -i nocturne-backup.key <run id>.zst.age | zstd -d -o nocturne-restored.sqlite
sqlite3 nocturne-restored.sqlite 'PRAGMA integrity_check'    # ok
```

**Switching the live database** to a restored file is not in the admin panel yet. Do it
with the service stopped:

1. Stop the service.
2. Rename the live file aside, never delete it:
   `mv data/db/lilith.sqlite data/db/lilith.sqlite.before-restore-<date>`.
3. Copy the restored file to `data/db/lilith.sqlite` (mode 0600, owned by the service user).
4. Start the service. Check `/health`, then `lilith audit verify --data data`.

## What a backup does not hold

- **The vault master key** (`data/vault.master`, 0600) is in no backup, on purpose: a
  backup leaked with its key would expose every stored secret. Exporting it is an
  owner-only feature (`vault-export`) that is **off by default** while its shape awaits
  sign-off. Until it ships, a lost machine loses every vault secret: after restoring on a
  new machine, re-enter each key in the admin panel (including the backup identity above).
- **Media and logs** (`data/media/`, `data/logs/`) are not in the database snapshot. Copy
  them with the bucket if you need them.
- **The config** (`lilith.toml`) lives with your deploy; keep it in your own repo.
