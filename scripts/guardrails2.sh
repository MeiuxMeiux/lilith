#!/usr/bin/env bash
# Guardrail lints, part 2. Each one guards a known failure mode:
#   heavy job    browsers and Lighthouse run under `prlimit --core=1` (a piped core pattern
#                ignores `ulimit -c 0`; core dumps can fill the disk) or through the build slot
#   workers      no unbounded fan-out (`xargs -P 0`, `parallel -j 0`): it can exhaust memory
#   ssh retry    a wait-for-ssh loop reuses one connection (ControlMaster) and backs off;
#                a bare retry loop looks like failed logins and can get the source IP blocked
#   bael caps    every bael.toml sets jobs, mem_limit_mb, scratch_budget_gb (unbounded
#                scratch can fill the disk), disk_warn_gb and disk_floor_gb (the system disk floor)
#   mail from    a `from = "..."` in config sends from the real domain, never a subdomain
#   one source   every ops/*.toml is read by something (unread manifest edits did nothing)
# Runtime halves: lilith-vault "sent to client" tag, the mail plugin's From check,
# `lilith doctor` disk.host_c, scripts/preflight.sh. CI cost gate lives in check.sh.
# Usage: guardrails2.sh [root]
set -euo pipefail
shopt -s lastpipe
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here/..}"
fail=0
hit() { local l; while IFS= read -r l; do echo "guardrails2: $1: $l"; fail=1; done; }
skip=(-name target -o -name node_modules -o -name dist -o -name .git -o -name fixtures)
w='(^|[^[:alnum:]_-])'
shells() {
  find . \( "${skip[@]}" \) -prune -o -type f \( -name justfile -o -name '*.just' \
    -o -name '*.just.tmpl' -o -name justfile.tmpl -o -name '*.sh' -o -name '*.sh.tmpl' \) \
    ! -name guardrails2.sh ! -path ./templates/product/scripts/check.sh.tmpl -print
}
heavy="${w}(lighthouse|chromium(-browser)?|google-chrome|playwright[[:space:]]+test)([[:space:]]|\$)"
shells | while IFS= read -r f; do
  { grep -nE "$heavy" "$f" | grep -vE 'prlimit|(^|[[:space:]/])nb[[:space:]]|guarded ' || true; } |
    hit "heavy job without prlimit --core=1 ($f)"
  { grep -nE "${w}(xargs[[:space:]].*-P[[:space:]]*0|parallel[[:space:]].*-j[[:space:]]*0)([[:space:]]|\$)" "$f" ||
    true; } | hit "unbounded workers ($f): cap the fan-out"
  if grep -qE "${w}(until|while)[[:space:]]+(!+[[:space:]]*)?ssh[[:space:]]" "$f" &&
    ! grep -q 'ControlMaster' "$f"; then
    echo "retry loop without ControlMaster" | hit "ssh retry ($f): reuse one connection, back off"
  fi
done
find . \( "${skip[@]}" \) -prune -o -type f \( -name bael.toml -o -name bael.toml.tmpl \) -print |
  while IFS= read -r f; do
    for k in jobs mem_limit_mb scratch_budget_gb disk_warn_gb disk_floor_gb; do
      grep -qE "^[[:space:]]*${k}[[:space:]]*=[[:space:]]*[0-9]" "$f" || echo "$k" | hit "bael cap missing ($f)"
    done
  done
two='\.(co|org|com)\.(uk|au|nz|br|jp|za|mx)"'
find . \( "${skip[@]}" \) -prune -o -type f \( -name '*.toml' -o -name '*.toml.tmpl' \) -print |
  while IFS= read -r f; do
    { grep -nE '^[[:space:]]*(from|mail_from|sender)[[:space:]]*=[[:space:]]*"[^"]*@[^".@]+\.[^".@]+\.[^"]+"' "$f" |
      grep -vE "@[^\".@]+$two" || true; } | hit "mail From on a subdomain ($f)"
  done
find . \( "${skip[@]}" \) -prune -o -type f -path '*/ops/*' \( -name '*.toml' -o -name '*.toml.tmpl' \) \
  -print | while IFS= read -r f; do
  b=$(basename "$f" .tmpl)
  grep -rqsF --exclude-dir=target --exclude-dir=node_modules --exclude-dir=.git \
    --exclude-dir=fixtures --exclude="$(basename "$f")" -- "ops/$b" . ||
    echo "nothing reads ops/$b" | hit "config never read ($f)"
done
[ "$fail" = 0 ] && echo "guardrails2: ok"
exit "$fail"
