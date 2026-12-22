#!/usr/bin/env bash
# LILITH-R3-02 Windows smoke from WSL: check the installer's .sha256, copy it with smoke-win.ps1 to a fresh
# Windows folder and run it there with the normal (unelevated) token. Usage: smoke-win.sh <setup.exe> [ps1 args].
# LILITH_WIN_TMP=<dir under /mnt/c> picks the parent folder (default: the Windows user's temp folder).
# Exit 0 all PASS, 1 a FAIL, 2 refused, 3 SKIP (no Windows here). Logs stay in the folder it prints.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[ $# -ge 1 ] || { echo "usage: smoke-win.sh <setup.exe> [ps1 args]"; exit 2; }
exe=$(realpath "$1"); shift
[ -f "$exe" ] || { echo "smoke-win: no $exe"; exit 2; }
for t in powershell.exe wslpath; do
  command -v "$t" >/dev/null || { echo "SKIP smoke-win: no $t (needs WSL on Windows)"; exit 3; }
done
want=$(cut -d' ' -f1 "$exe.sha256" 2>/dev/null) || { echo "FAIL sha256: no $exe.sha256"; exit 1; }
[ "$(sha256sum "$exe" | cut -d' ' -f1)" = "$want" ] || { echo "FAIL sha256: $exe does not match its .sha256"; exit 1; }
echo "PASS sha256 matches"
ver=$(basename "$exe" | sed -n 's/^lilith-\([0-9][0-9.]*\)-windows-.*/\1/p')
ps=(powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass)
base=${LILITH_WIN_TMP:-$(wslpath "$(cd /mnt/c && "${ps[@]}" -Command '[IO.Path]::GetTempPath()' </dev/null | tr -d '\r\n')")}
dir=$(mktemp -d "$base/lilith-smoke-win.XXXXXX")
cp "$exe" "$dir/setup.exe" && cp "$here/smoke-win.ps1" "$dir/"
w=$(wslpath -w "$dir")
cd "$dir"
rc=0
timeout 600 "${ps[@]}" -File "$w\\smoke-win.ps1" -Installer "$w\\setup.exe" -Root "$w" -Version "$ver" "$@" \
  </dev/null 2>&1 | tr -d '\r' | tee "$dir/smoke.log" || rc=${PIPESTATUS[0]}
echo "smoke-win: exit $rc, log $dir/smoke.log"
exit "$rc"
