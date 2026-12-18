#!/usr/bin/env bash
# Cerberus (LILITH-W7-06): outbound chat messages leave only through the channels outbox.
# `Adapter::transmit` may be called from plugins/channels/src/worker.rs alone; an adapter
# defines `fn transmit`, nobody else calls `.transmit(`. Tests go through the outbox too.
# Usage: cerberus.sh [root]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here/..}"
dirs=(); for d in crates plugins apps templates; do [ -d "$d" ] && dirs+=("$d"); done
[ "${#dirs[@]}" -gt 0 ] || { echo "cerberus: ok (nothing to scan)"; exit 0; }
hits=$(grep -rnE '(\.|::)transmit[[:space:]]*\(' "${dirs[@]}" --include='*.rs' \
  --exclude-dir=target --exclude-dir=node_modules \
  | grep -v '^plugins/channels/src/worker\.rs:' | grep -vE ':[[:space:]]*(//|\*)' || true)
if [ -n "$hits" ]; then
  echo "CERBERUS VIOLATION: only the channels outbox worker may call Adapter::transmit:"
  echo "$hits" | sed 's/^/cerberus: /'
  exit 1
fi
echo "cerberus: ok"
