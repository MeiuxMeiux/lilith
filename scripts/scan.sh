#!/usr/bin/env bash
# Secret scan (Q0-03): gitleaks over the working tree and the full git history, redacted.
#   scripts/scan.sh [repo-dir]   scan a repo (default: this repo); exit 1 on any finding
#   scripts/scan.sh --selftest   plant fake tokens in a temp clone and prove each is caught
# Fake tokens are generated at runtime, so no token-shaped literal lives in this file.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
config="$root/.gitleaks.toml"

command -v gitleaks >/dev/null || { echo "scan: gitleaks not installed (just doctor)" >&2; exit 2; }

scan_repo() {
  local dir="$1"
  gitleaks dir "$dir" --config "$config" --redact --no-banner --exit-code 1
  gitleaks git "$dir" --config "$config" --redact --no-banner --exit-code 1
}

hex() { head -c "$(( $1 / 2 + 1 ))" /dev/urandom | od -An -tx1 | tr -d ' \n' | cut -c1-"$1"; }
alnum() { head -c 256 /dev/urandom | tr -dc 'A-Za-z0-9' | cut -c1-"$1"; }
uuid() { local h; h="$(hex 32)"; echo "${h:0:8}-${h:8:4}-${h:12:4}-${h:16:4}-${h:20:12}"; }

# One planted line per custom rule: "<rule-id>|<file content>".
plants() {
  echo "lilith-postmark-token|POSTMARK_SERVER_TOKEN=\"$(uuid)\""
  echo "lilith-cloudflare-token|cloudflare_api_token = \"$(alnum 40)\""
  echo "lilith-r2-secret|r2_secret_access_key: $(hex 64)"
  echo "lilith-openrouter-key|key = \"sk-or-v1-$(hex 64)\""
  echo "lilith-imagerouter-key|IMAGEROUTER_API_KEY=$(alnum 48)"
}

# No rm here (no-wipe guard): the temp clone lives under $TMPDIR and is left for the OS.
selftest() {
  local tmp; tmp="$(mktemp -d "${TMPDIR:-/tmp}/lilith-scan.XXXXXX")"
  git clone -q --no-local "$root" "$tmp/clean"
  scan_repo "$tmp/clean" >/dev/null 2>&1 || { echo "selftest: clean clone not green" >&2; exit 1; }
  git clone -q --no-local "$root" "$tmp/c"
  local ids=() id line n=0 fail=0
  while IFS='|' read -r id line; do
    n=$((n + 1)); ids+=("$id"); printf '%s\n' "$line" > "$tmp/c/planted$n.env"
  done < <(plants)
  gitleaks dir "$tmp/c" --config "$config" --redact --no-banner -l error \
    --report-format json --report-path "$tmp/tree.json" --exit-code 0
  # Commit then delete: the history scan must still find every plant.
  local g=(git -C "$tmp/c" -c user.name=t -c user.email=t@example.invalid)
  "${g[@]}" add planted*.env; "${g[@]}" commit -qm plant
  "${g[@]}" rm -q planted*.env; "${g[@]}" commit -qm unplant
  gitleaks git "$tmp/c" --config "$config" --redact --no-banner -l error \
    --report-format json --report-path "$tmp/hist.json" --exit-code 0
  for id in "${ids[@]}"; do
    for where in tree hist; do
      grep -q "\"RuleID\": \"$id\"" "$tmp/$where.json" \
        || { echo "selftest: $where missed $id" >&2; fail=1; }
    done
    echo "selftest: checked $id (tree + history)"
  done
  [ "$fail" -eq 0 ] || exit 1
  echo "selftest: ok ($tmp)"
}

case "${1:-}" in
  --selftest) selftest ;;
  "") scan_repo "$root" ;;
  *) scan_repo "$1" ;;
esac
