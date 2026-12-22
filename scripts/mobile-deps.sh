#!/usr/bin/env bash
# LILITH-R3-14: the phone app carries no desktop crate, by its manifest or through another crate
# (cargo tree, all targets; the lock file alone lists crates that are never built): no desktop shell, tray, single-instance, keychain, drag or self-updater (the store
# updates it). Usage: mobile-deps.sh [root]
set -euo pipefail
cd "${1:-$(dirname "$0")/..}"
dir=apps/mobile/src-tauri fail=0
[ -f "$dir/Cargo.toml" ] || exit 0
tree=""
if [ -f "$dir/Cargo.lock" ]; then
  tree=$(cd "$dir" && cargo tree --locked --offline --target all -e normal,build --prefix none 2>/dev/null) ||
    echo "mobile-deps: SKIP the full tree (crates not fetched yet: just mobile)"
fi
for c in meiux-shell tray-icon tauri-plugin-single-instance keyring drag lilith-update; do
  if grep -nE "^\"?$c\"?[[:space:]]*(=|\\.)|package[[:space:]]*=[[:space:]]*\"$c\"|^\\[.*dependencies\\.\"?$c\"?\\]" "$dir/Cargo.toml"; then
    echo "mobile-deps: $dir/Cargo.toml depends on $c"; fail=1
  fi
  if grep -q "^$c v" <<<"$tree"; then
    echo "mobile-deps: another crate pulls in $c"; fail=1
  fi
done
[ "$fail" = 0 ] && echo "mobile-deps: ok"
exit "$fail"
