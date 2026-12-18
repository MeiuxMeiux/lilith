#!/usr/bin/env bash
# Egress guard (K1-06): crates/lilith-egress is the only HTTP client in the workspace.
# Fails on an HTTP client constructor or crate outside it: reqwest::Client::new,
# Client::builder, reqwest::blocking, ureq, isahc, attohttpc, surf, curl, a hyper
# client, or a manifest depending on one of those crates. Usage: egress.sh [root]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here/..}"
dirs=(); for d in crates plugins apps templates; do [ -d "$d" ] && dirs+=("$d"); done
[ "${#dirs[@]}" -gt 0 ] || { echo "egress: ok (nothing to scan)"; exit 0; }
code='reqwest::(Client::new|blocking)|Client::builder[[:space:]]*\(|(^|[^[:alnum:]_])(ureq|isahc|attohttpc|surf|curl)::'
code+='|hyper::client|hyper_util::client|(^|[^[:alnum:]_])use[[:space:]]+reqwest\b'
deps='^[[:space:]]*(reqwest|ureq|isahc|attohttpc|surf|curl|hyper-util)[[:space:]]*(=|\.)'
ex=(--exclude-dir=target --exclude-dir=node_modules --exclude-dir=lilith-egress)
hits=$( { grep -rnE "$code" "${dirs[@]}" --include='*.rs' "${ex[@]}" || true
          grep -rnE "$deps" "${dirs[@]}" --include='Cargo.toml' "${ex[@]}" || true; } )
if [ -n "$hits" ]; then
  echo "EGRESS VIOLATION: outbound HTTP goes through crates/lilith-egress only:"
  echo "$hits" | sed 's/^/egress: /'
  exit 1
fi
echo "egress: ok"
