#!/usr/bin/env bash
# LILITH-R3-04 upgrade proof: the OLD lilithd makes a scratch data dir with every default plugin on,
# the NEW lilithd boots on a copy of it. Checks: nothing in the schema lost, applied migrations unchanged,
# a snapshot iff something was applied, the audit chain verifies before and after, and the OLD lilithd
# meets a newer database with the plain message. No root, no install, loopback only, mktemp dirs.
# Usage: pkg-upgrade.sh [old] [new]; each is a .deb (its .sha256 is checked) or a lilithd binary.
# Defaults: target/upgrade/lilith-<OLD_VERSION>-linux-x86_64.deb, target/debug/lilithd.
# SKIP (3) when a file or tool is missing, or the old binary cannot load on this host.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
ver=${OLD_VERSION:-0.2.1}
old=${1:-$root/target/upgrade/lilith-$ver-linux-x86_64.deb} new=${2:-$root/target/debug/lilithd}
cli=${LILITH_CLI:-$root/target/debug/lilith} hop=$root/fixtures/upgrade/hop.py
if [ ! -f "$old" ]; then
  echo "SKIP pkg-upgrade: no $old. Fetch it: gh release download v$ver -R MeiuxMeiux/lilith -p '*.deb*' -D target/upgrade"; exit 3
fi
for f in "$new" "$cli"; do [ -f "$f" ] || { echo "SKIP pkg-upgrade: no $f"; exit 3; }; done
for t in curl python3 dpkg-deb; do command -v "$t" >/dev/null || { echo "SKIP pkg-upgrade: no $t"; exit 3; }; done
tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-pkg-upgrade.XXXXXX")
pid=""
trap '[ -z "$pid" ] || kill -KILL "$pid" 2>/dev/null || true' EXIT
fail() { echo "pkg-upgrade: FAIL $* ($tmp)"; exit 1; }
unpack() { # <deb|binary> <name> -> the lilithd path
  case "$1" in
    *.deb) (cd "$(dirname "$1")" && sha256sum -c --status "$(basename "$1").sha256") || fail "$1 does not match its .sha256" >&2
      dpkg-deb -x "$1" "$tmp/$2" && echo "$tmp/$2/usr/bin/lilithd";;
    *) echo "$1";;
  esac
}
old_bin=$(unpack "$old" old) && new_bin=$(unpack "$new" new)
if ldd "$old_bin" 2>&1 | grep -q 'not found'; then
  echo "SKIP pkg-upgrade: $(basename "$old") does not load here: $(ldd "$old_bin" 2>&1 | grep -m1 'not found')"; exit 3
fi
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
start() { # <bin> <dir>
  (cd "$2" && exec env -i HOME="$2" PATH=/usr/bin:/bin "$1" --config lilith.toml --listen "127.0.0.1:$port" \
    --ui "$root/ui/admin/shell/dist" --web "$root") >>"$2/out.log" 2>>"$2/err.log" &
  pid=$!
}
boot() { # <bin> <dir>: up, /health 200, TERM, exit 0
  local i rc=0
  start "$1" "$2"
  for ((i = 0; i < 120; i++)); do
    curl -fsS "http://127.0.0.1:$port/health" >/dev/null 2>&1 && break
    kill -0 "$pid" 2>/dev/null || { tail -3 "$2/err.log"; pid=""; fail "$1 exited early"; }
    sleep 0.25
  done
  [ "$i" -lt 120 ] || fail "$1 never answered /health"
  kill -TERM "$pid"; wait "$pid" || rc=$?; pid=""
  [ "$rc" = 0 ] || fail "$1 stopped with $rc"
}
audit() { local o; o=$("$cli" audit verify --data "$1/data") || fail "audit chain broken in $1: $o" >&2; echo "${o%%$'\n'*}"; }
db=data/db/lilith.sqlite
snaps() { find "$1/data/db" -name 'lilith.sqlite.*.snapshot' | wc -l; }

mkdir -p "$tmp/a"
printf 'name = "Nocturne"\nslug = "nocturne"\ndata_dir = "data"\n' >"$tmp/a/lilith.toml"
boot "$old_bin" "$tmp/a"
ids=$(sed -n 's/^default = \[\(.*\)\]$/\1/p' "$root/apps/lilithd/Cargo.toml" | tr -d '" ')
python3 -I "$hop" plugins "$tmp/a/$db" "$ids" "$ver"
boot "$old_bin" "$tmp/a"
chain=$(audit "$tmp/a"); echo "old: $chain"
[ -z "${KEEP_OLD:-}" ] || { cp -a "$tmp/a" "$KEEP_OLD"; echo "old data dir copied to $KEEP_OLD"; }

cp -a "$tmp/a" "$tmp/b"; had=$(snaps "$tmp/b")
boot "$new_bin" "$tmp/b"
line=$(python3 -I "$hop" compare "$tmp/a/$db" "$tmp/b/$db") || fail "schema: $line"
echo "new: $line"
applied=${line##* }; made=$(($(snaps "$tmp/b") - had))
if [ "$applied" -gt 0 ]; then [ "$made" -ge 1 ] || fail "no snapshot before $applied migrations"
else [ "$made" = 0 ] || fail "a snapshot with nothing to apply"; echo "new: the two versions have the same schema"; fi
echo "new: $(audit "$tmp/b")" # a boot adds rows; hop.py checked that the old ones are the same

# the old server on a database a newer release migrated: a core table newer = no boot; a plugin newer =
# it says so and leaves that plugin's migrations alone (the plugin stays on: GAPS G8)
msg='newer Lilith'
cp -a "$tmp/b" "$tmp/c"; python3 -I "$hop" newer "$tmp/c/$db" auth-rbac
rc=0; start "$old_bin" "$tmp/c"; timeout 20 tail --pid="$pid" -f /dev/null || fail "the old lilithd runs on newer core tables"
wait "$pid" || rc=$?; pid=""
if [ "$rc" = 0 ] || ! tail -5 "$tmp/c/err.log" | grep -q "$msg"; then fail "old lilithd: exit $rc, no plain message"; fi
echo "old lilithd, newer core tables: refused, exit $rc"
cp -a "$tmp/b" "$tmp/d"; python3 -I "$hop" newer "$tmp/d/$db" content
boot "$old_bin" "$tmp/d"
grep -q "not applied: content.*$msg" "$tmp/d/err.log" || fail "no plain message for a newer plugin"
echo "old lilithd, newer plugin tables: boots, names the plugin"
echo "pkg-upgrade: ok ($tmp)"
