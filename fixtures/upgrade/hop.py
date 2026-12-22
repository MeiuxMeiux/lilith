"""Probes for e2e/client/pkg-upgrade.sh, on scratch copies only (see README.md).

hop.py plugins DB ID[,ID..] VERSION   switch the default plugins on (they migrate once on)
hop.py compare OLD.sqlite NEW.sqlite  nothing lost, applied and audit rows the same; prints counts
hop.py newer DB OWNER                 record one migration of OWNER no build knows (a newer release)
"""
import sqlite3
import sys


def ro(path):
    return sqlite3.connect(f"file:{path}?mode=ro", uri=True)


def shape(c):
    out = set(c.execute("SELECT type, name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'"))
    for (t,) in c.execute("SELECT name FROM sqlite_master WHERE type = 'table'").fetchall():
        out |= {("column", f"{t}.{r[1]}") for r in c.execute(f'PRAGMA table_info("{t}")')}
    return out


def ledger(c):
    return {(p, v): s for p, v, s in c.execute("SELECT plugin, version, checksum FROM _migrations")}


def main(cmd, db, *rest):
    if cmd == "plugins":
        c = sqlite3.connect(db)
        ids, ver = rest[0].split(","), rest[1]
        c.executemany("INSERT INTO kernel_plugins (id, enabled, version) VALUES (?, 1, ?) "
                      "ON CONFLICT (id) DO UPDATE SET enabled = 1", [(i, ver) for i in ids])
        c.commit()
        print(f"plugins on: {len(ids)}")
    elif cmd == "newer":
        c = sqlite3.connect(db)
        cols = [r[1] for r in c.execute("PRAGMA table_info(_migrations)") if r[1] != "version"]
        names = ", ".join(cols)
        c.execute(f"INSERT INTO _migrations ({names}, version) SELECT {names}, version + 1 "
                  "FROM _migrations WHERE plugin = ? ORDER BY version DESC LIMIT 1", rest)
        c.commit()
    else:
        a, b = ro(db), ro(rest[0])
        lost = sorted(shape(a) - shape(b))
        la, lb = ledger(a), ledger(b)
        moved = sorted(k for k in la if lb.get(k) != la[k])
        if lost or moved:
            sys.exit(f"FAIL lost {lost[:10]} ({len(lost)}), migrations changed or gone {moved}")
        rows = "SELECT * FROM audit_log ORDER BY rowid"
        old = a.execute(rows).fetchall()
        if not old or b.execute(rows).fetchall()[:len(old)] != old:
            sys.exit(f"FAIL audit rows changed or none to compare ({len(old)})")
        print(f"kept {len(shape(a))} schema objects, {len(la)} migrations; new {len(lb) - len(la)}")


main(*sys.argv[1:])
