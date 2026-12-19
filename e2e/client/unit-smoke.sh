#!/usr/bin/env bash
# HEARTH-11a Linux deb user mode: the systemd USER unit the deb ships
# (apps/client/linux/lilithd.service) runs as written, no root: %h -> a mktemp HOME,
# /usr/bin/lilithd -> the built lilithd, /usr/lib/Lilith -> the repo (ui/ beside it, like
# the install), the port -> a free one. It must print the owner setup link, serve the
# wizard page and /health on loopback, write only under that HOME, and exit 0 on TERM.
# Static legs: no User=/Group=, loopback listen, the start condition is the config.
# SKIP (3) when a binary or a tool is missing. Usage: unit-smoke.sh [unit-file]
# LILITHD / LILITH_LIB point it at an unpacked package instead (e2e/client/pkg-smoke.sh).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
unit=${1:-$root/apps/client/linux/lilithd.service}
lilithd=${LILITHD:-$root/target/debug/lilithd}
lib=${LILITH_LIB:-$root}
for f in "$unit" "$lilithd" "$lib/ui/admin/shell/dist/li-admin-shell.js"; do
  [ -f "$f" ] || { echo "SKIP unit-smoke: no $f"; exit 3; }
done
for t in curl timeout python3; do
  command -v "$t" >/dev/null || { echo "SKIP unit-smoke: no $t"; exit 3; }
done
fail() { echo "unit-smoke: FAIL $*"; exit 1; }

# 1. static: a user unit, loopback only, started by the config the person (or tray) writes
grep -Eq '^(User|Group)=' "$unit" && fail "unit sets User=/Group= (a user unit runs as the person)"
exec_line=$(sed -n 's/^ExecStart=//p' "$unit")
[ -n "$exec_line" ] || fail "no ExecStart"
cond=$(sed -n 's/^ConditionPathExists=//p' "$unit")
[[ $exec_line == *"--config $cond"* ]] || fail "ConditionPathExists ($cond) is not the --config file"
[[ $exec_line =~ --listen\ 127\.0\.0\.1:[0-9]+ ]] || fail "listen is not loopback: $exec_line"
wd=$(sed -n 's/^WorkingDirectory=//p' "$unit")

# 2. run it as written in a scratch HOME
tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-unit-smoke.XXXXXX")
home=$tmp/home
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
cmd=${exec_line//%h/$home}
cmd=${cmd//\/usr\/lib\/Lilith/$lib}
cmd=${cmd/\/usr\/bin\/lilithd/$lilithd}
cmd=$(sed -E "s/--listen 127\.0\.0\.1:[0-9]+/--listen 127.0.0.1:$port/" <<<"$cmd")
[[ $cmd == "$lilithd "* ]] || fail "ExecStart does not start /usr/bin/lilithd"
cfg=${cond//%h/$home}
mkdir -p "$(dirname "$cfg")" "${wd//%h/$home}"
printf 'name = "My site"\nslug = "site"\ndata_dir = "data"\n' >"$cfg" # the tray's first-run toml
read -ra argv <<<"$cmd"
(cd "${wd//%h/$home}" && exec env -i HOME="$home" PATH=/usr/bin:/bin "${argv[@]}") >>"$tmp/out.log" 2>>"$tmp/err.log" &
pid=$!
stop() { kill -KILL "$pid" 2>/dev/null || true; }
link=""
for ((i = 0; i < 60; i++)); do
  link=$(grep -Eo 'https?://[^ ]+/admin[^ ]*' "$tmp/out.log" | head -1 || true)
  [ -n "$link" ] && curl -fsS "http://127.0.0.1:$port/health" >/dev/null 2>&1 && break
  kill -0 "$pid" 2>/dev/null || { tail -5 "$tmp/err.log"; fail "lilithd exited early ($tmp)"; }
  sleep 0.5
done
[ -n "$link" ] || { stop; fail "no setup link printed ($tmp/out.log)"; }
echo "up: setup link printed, /health on 127.0.0.1:$port"
page=${link%%#*}; page="http://127.0.0.1:$port/${page#*://*/}"
code=$(curl -s -o "$tmp/page.html" -w '%{http_code}' "$page")
if [ "$code" != 200 ] || ! grep -qi '<html' "$tmp/page.html"; then stop; fail "wizard page $page -> $code"; fi
js=$(grep -Eo '/admin/assets/li-admin-shell\.[0-9a-f]+\.js' "$tmp/page.html" | head -1 || true)
[ -n "$js" ] || { stop; fail "wizard page loads no admin shell (--ui dir not found?)"; }
code=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$port$js")
[ "$code" = 200 ] || { stop; fail "admin shell $js -> $code"; }
echo "wizard: $page -> 200, shell $js -> 200"
[ -d "$home/.local/share/lilith/data" ] || { stop; fail "no data dir under the scratch HOME"; }
kill -TERM "$pid"
rc=0; timeout 15 tail --pid="$pid" -f /dev/null || rc=$?
[ "$rc" = 0 ] || { stop; fail "lilithd did not stop on TERM"; }
rc=0; wait "$pid" || rc=$?
[ "$rc" = 0 ] || fail "TERM exit code $rc ($tmp/err.log)"
echo "stop: TERM -> exit 0"
echo "unit-smoke: ok ($tmp)"
