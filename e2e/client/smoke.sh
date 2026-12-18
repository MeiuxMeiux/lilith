#!/usr/bin/env bash
# BETA-APP-04: Linux desktop smoke. The built AppImage starts headless under Xvfb with
# `prlimit --core=1` in a scratch HOME, its window title is seen, and it exits clean on TERM.
# Never touches the real profile: HOME and every XDG dir point into a fresh mktemp dir that is
# kept (path printed) for the log; nothing is deleted. No network is needed (stub Core on loopback).
# Usage: e2e/client/smoke.sh [path/to/lilith.AppImage]   (default target/client-build/linux/lilith.AppImage)
# Exit: 0 pass, 1 fail, 3 SKIP (no AppImage or no Xvfb tooling).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
app=${1:-$root/target/client-build/linux/lilith.AppImage}
title=${SMOKE_TITLE:-Lilith}
wait_s=${SMOKE_WAIT_S:-45}

[ -f "$app" ] || { echo "SKIP client-smoke: no AppImage at $app (just client-build linux)"; exit 3; }
for t in xvfb-run xwininfo prlimit timeout; do
  command -v "$t" >/dev/null || { echo "SKIP client-smoke: no $t"; exit 3; }
done
[ -x "$app" ] || chmod u+x "$app"

tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-client-smoke.XXXXXX")
mkdir -p "$tmp"/{home,config,data,cache,state} && install -d -m 700 "$tmp/run"
log=$tmp/app.log

# Runs inside xvfb-run (DISPLAY set): start, look for the title, TERM, collect the status.
# shellcheck disable=SC2329 # sent as text (declare -f) to bash -c under xvfb-run
inner() {
  local app=$1 title=$2 wait_s=$3 log=$4 pid seen="" i rc
  (cd "$HOME" && exec prlimit --core=1 "$app") >"$log" 2>&1 &
  pid=$!
  for ((i = 0; i < wait_s * 2; i++)); do
    if xwininfo -root -tree 2>/dev/null | grep -qF "\"$title\""; then seen=1; break; fi
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.5
  done
  [ -n "$seen" ] && echo "seen: window \"$title\" after $((i / 2))s" || echo "missing: no window \"$title\""
  kill -TERM "$pid" 2>/dev/null || true
  for ((i = 0; i < 20; i++)); do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
  kill -0 "$pid" 2>/dev/null && { kill -KILL "$pid" 2>/dev/null; echo "hung: still alive 10s after TERM"; }
  set +e; wait "$pid"; rc=$?; set -e
  echo "exit: $rc"
}
# Not `export -f`: xvfb-run is a sh script and sh drops BASH_FUNC_* from the environment.

out=$(env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS \
  HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config" XDG_DATA_HOME="$tmp/data" \
  XDG_CACHE_HOME="$tmp/cache" XDG_STATE_HOME="$tmp/state" XDG_RUNTIME_DIR="$tmp/run" \
  GDK_BACKEND=x11 APPIMAGE_EXTRACT_AND_RUN=1 LIBGL_ALWAYS_SOFTWARE=1 \
  WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  timeout $((wait_s + 40)) xvfb-run -a -s "-screen 0 1280x800x24" \
  bash -c "$(declare -f inner)"'; inner "$@"' _ "$app" "$title" "$wait_s" "$log" 2>&1) || true
echo "$out"

fail=0
grep -q '^seen:' <<<"$out" || { echo "FAIL: window title \"$title\" not seen"; fail=1; }
grep -q '^hung:' <<<"$out" && { echo "FAIL: did not exit within 10s of TERM"; fail=1; }
rc=$(sed -n 's/^exit: //p' <<<"$out" | tail -1)
case "$rc" in
  0 | 143) ;; # clean exit or the TERM we sent
  "") echo "FAIL: no exit status (timeout)"; fail=1 ;;
  *) echo "FAIL: exit $rc (crash or error)"; fail=1 ;;
esac
grep -qiE 'panicked|segmentation fault|core dumped' "$log" 2>/dev/null && { echo "FAIL: crash text in $log"; fail=1; }
cores=$(find "$tmp" -type f \( -name core -o -name 'core.[0-9]*' \) | head -1)
[ -n "$cores" ] && { echo "FAIL: core file $cores"; fail=1; }

echo "client-smoke: scratch kept at $tmp (log $log)"
if [ "$fail" -eq 0 ]; then echo "PASS client-smoke linux"; else tail -20 "$log" 2>/dev/null; fi
exit "$fail"
