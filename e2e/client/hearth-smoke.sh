#!/usr/bin/env bash
# HEARTH-05 Linux smoke: the desktop app with lilithd beside it starts lilithd (tray),
# lilithd answers /health, kill -9 brings a new lilithd, TERM on the app leaves no
# lilithd behind. Scratch HOME/XDG under a mktemp dir; the app binary is copied there
# with lilithd and ui/ symlinked beside it, like an install folder. SKIP (3) when a
# binary or a tool is missing.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
app=${1:-$root/apps/client/src-tauri/target/debug/lilith-desktop}
lilithd=$root/target/debug/lilithd
for f in "$app" "$lilithd" "$root/ui/admin/shell/dist/li-admin-shell.js"; do
  [ -f "$f" ] || { echo "SKIP hearth-smoke: no $f"; exit 3; }
done
for t in xvfb-run pgrep timeout curl; do
  command -v "$t" >/dev/null || { echo "SKIP hearth-smoke: no $t"; exit 3; }
done

tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-hearth-smoke.XXXXXX")
mkdir -p "$tmp"/{inst,home,config,data,cache,state} && install -d -m 700 "$tmp/run"
cp "$app" "$tmp/inst/lilith" && ln -s "$lilithd" "$tmp/inst/lilithd" && ln -s "$root/ui" "$tmp/inst/ui"

# shellcheck disable=SC2329 # run via declare -f inside xvfb-run
inner() {
  local tmp=$1 pid kid="" kid2="" port="" i
  (cd "$HOME" && exec "$tmp/inst/lilith") >>"$tmp/app.log" 2>&1 &
  pid=$!
  for ((i = 0; i < 120; i++)); do
    kid=$(pgrep -P "$pid" -x lilithd || true)
    port=$(cat "$(find "$tmp/config" "$tmp/data" -name hearth.port 2>/dev/null | head -1)" 2>/dev/null || true)
    [ -n "$kid" ] && [ -n "$port" ] && curl -fsS "http://127.0.0.1:$port/health" >/dev/null 2>&1 && break
    kill -0 "$pid" 2>/dev/null || { echo "fail: app exited early"; return 1; }
    sleep 0.5
  done
  [ -n "$kid" ] && [ -n "$port" ] || { echo "fail: no lilithd child"; kill -KILL "$pid"; return 1; }
  echo "up: lilithd $kid on port $port"
  kill -KILL "$kid"
  for ((i = 0; i < 60; i++)); do
    kid2=$(pgrep -P "$pid" -x lilithd || true)
    [ -n "$kid2" ] && [ "$kid2" != "$kid" ] && curl -fsS "http://127.0.0.1:$port/health" >/dev/null 2>&1 && break
    sleep 0.5
  done
  [ -n "$kid2" ] && [ "$kid2" != "$kid" ] || { echo "fail: no restart after kill -9"; kill -KILL "$pid"; return 1; }
  echo "restarted: lilithd $kid2"
  kill -TERM "$pid"
  for ((i = 0; i < 30; i++)); do kill -0 "$pid" 2>/dev/null || kill -0 "$kid2" 2>/dev/null || break; sleep 0.5; done
  kill -0 "$kid2" 2>/dev/null && { echo "fail: lilithd $kid2 outlived the app"; kill -KILL "$kid2" "$pid"; return 1; }
  kill -KILL "$pid" 2>/dev/null || true
  echo "quit: no lilithd left"
}

set +e
env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS \
  HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config" XDG_DATA_HOME="$tmp/data" \
  XDG_CACHE_HOME="$tmp/cache" XDG_STATE_HOME="$tmp/state" XDG_RUNTIME_DIR="$tmp/run" \
  GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 \
  timeout 120 xvfb-run -a -s "-screen 0 1280x800x24" \
  bash -c "$(declare -f inner)"'; inner "$@"' _ "$tmp"
rc=$?
set -e
if [ "$rc" -eq 0 ]; then
  echo "hearth-smoke: ok ($tmp)"
else
  echo "hearth-smoke: FAIL ($tmp/app.log)"
  tail -5 "$tmp/app.log"
fi
exit "$rc"
