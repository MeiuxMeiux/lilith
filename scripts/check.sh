#!/usr/bin/env bash
# House guards. Each check prints one line per finding; any failure exits 1.
# Usage: scripts/check.sh [root]. With no root it checks the repo and then runs the
# guard self-tests (scripts/tests/run.sh), which call this script on temp trees.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=${1:-"$here/.."}
cd "$root"
fail=0
"$here/nowipe.sh" . || fail=1
"$here/rawcolor.sh" . || fail=1
"$here/fontcdn.sh" . || fail=1
"$here/fontcap.sh" . || fail=1
"$here/egress.sh" . || fail=1
"$here/cerberus.sh" . || fail=1
"$here/clicontract.sh" . || fail=1
"$here/no-native-controls.sh" . || fail=1
"$here/guardrails.sh" . || fail=1
"$here/guardrails2.sh" . || fail=1
"$here/vizeiux-verify.sh" . || fail=1
"$here/meiux-shell-verify.sh" . || fail=1
"$here/mobile-deps.sh" . || fail=1
# LILITH-R3-06 the public README names the workspace version and no other
if [ -f oss/overlay/README.md ]; then
  v=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
  if grep -q "This is the $v beta" oss/overlay/README.md && ! grep -nE '\b[0-9]+\.[0-9]+\.[0-9]+\b' oss/overlay/README.md | grep -vE "\b${v//./\\.}\b|127\.0\.0\.1"; then
    echo "readme-version: $v ok"
  else echo "readme-version: oss/overlay/README.md does not match workspace version $v"; fail=1; fi
fi
# testkit (SoftKey passkeys, test rigs) never reaches a normal lilithd build: dev-dependencies only
if [ -f apps/lilithd/Cargo.toml ] && ! cargo tree -p lilithd -e features --edges normal --offline 2>&1 | awk '/testkit|^error/ { print "testkit: normal lilithd build (move it to [dev-dependencies]): " $0; bad = 1 } END { exit bad }'; then fail=1; fi

# cards: "### ID Title", then Wave/Depends/Paths, Goal, Accept lines in that order;
# IDs unique and well formed, the ID digit is the wave, every dependency exists.
if [ -f docs/CARDS.md ]; then
  if out=$(awk '
    function bad(m) { print "cards: line " NR ": " m; err = 1 }
    /^## Wave [0-9]+/ { wave = $3 + 0; sub(/:$/, "", wave) }
    /^### / {
      if (want) bad("card " id " is missing its " want " line")
      id = $2; n++
      if (id !~ /^[A-Z][0-9]+-[0-9]+$/ || NF < 3) bad("bad card heading: " $0)
      if (id in seen) bad("duplicate card id " id)
      seen[id] = 1; w = id; sub(/^[A-Z]/, "", w); sub(/-.*/, "", w)
      if (w + 0 != wave) bad(id " sits under Wave " wave)
      want = "Wave"; next
    }
    want == "Wave" {
      if ($0 !~ /^Wave [0-9]+ \| Depends: [^|]+ \| Paths: [^ ]/) { bad(id " bad header: " $0); want = ""; next }
      split($0, p, " \\| "); d = p[2]; sub(/^Depends: /, "", d)
      if (d != "none") { k = split(d, ds, /, */); for (i = 1; i <= k; i++) dep[id] = dep[id] " " ds[i] }
      want = "Goal"; next
    }
    want == "Goal" { if ($0 !~ /^Goal: ./) bad(id " missing Goal line"); want = "Accept"; next }
    want == "Accept" { if ($0 !~ /^Accept: ./) bad(id " missing Accept line"); want = ""; next }
    END {
      if (want) bad("card " id " is missing its " want " line")
      for (c in dep) { k = split(dep[c], ds, " "); for (i = 1; i <= k; i++)
        if (ds[i] ~ /^[A-Z][0-9]+-[0-9]+$/ && !(ds[i] in seen)) { print "cards: " c " depends on unknown " ds[i]; err = 1 } }
      if (n == 0) { print "cards: no cards found"; err = 1 }
      if (!err) print "cards: " n " ok"
      exit err
    }' docs/CARDS.md); then echo "$out"; else echo "$out"; fail=1; fi
fi

# code files stay small (150 lines); notes are capped by scripts/notecap.sh
while IFS= read -r f; do
  n=$(wc -l < "$f"); [ "$n" -le 150 ] || { echo "too long ($n lines, cap 150): $f"; fail=1; }
done < <(find crates plugins apps ui templates scripts e2e \
  \( -name target -o -name node_modules -o -name dist \) -prune -o -type f \
  \( -name '*.rs' -o -name '*.sh' -o -name '*.sql' -o -name '*.ts' -o -name '*.js' \
     -o -name '*.svelte' \) -print 2>/dev/null)

# CI cost gate: no macOS/Windows runner, and push jobs must carry the [ci] gate. REL2-A: only
# release.yml may build on them (free on the public repo), and only by hand: no other trigger.
for w in .github/workflows/*.yml .github/workflows/*.yaml; do
  [ -e "$w" ] || continue
  if [ "$w" = .github/workflows/release.yml ]; then
    trig=$(awk '/^on:/ { on = 1; next } /^[^ #]/ { on = 0 } on && /^  [a-z_]+:/ { print $1 }' "$w")
    if [ "$trig" != "workflow_dispatch:" ]; then
      echo "ci: release.yml must stay workflow_dispatch only"; fail=1; fi
    # G7: the linux leg stays on the runner whose glibc is the floor (22.04 = 2.35, 24.04 = 2.39)
    leg=$(sed -n 's/^ *- { os: \([a-z0-9.-]*\), target: linux }.*/\1/p' "$w")
    case "$leg $("$here/glibc-floor.sh" --print)" in
      "ubuntu-22.04 2.35"|"ubuntu-24.04 2.39") ;;
      *) echo "ci: release.yml linux runner '$leg' does not match the floor in scripts/glibc-floor.sh"; fail=1;;
    esac
    conf=apps/client/src-tauri/tauri.release.conf.json
    if [ -f "$conf" ] && ! grep -qF "libc6 (>= $("$here/glibc-floor.sh" --print))" "$conf"; then
      echo "ci: $conf deb depends does not name the glibc floor"; fail=1; fi
  elif grep -qEi '(runs-on|os):.*(macos|windows)' "$w"; then echo "ci: paid runner in $w"; fail=1; fi
  if grep -qE '^  push:' "$w" && ! grep -q "\[ci\]" "$w"; then echo "ci: ungated push in $w"; fail=1; fi
done

# no secret read from the environment in code; only the kernel config module may
# name such variables (and even it must not read key material: keys enter via the GUI)
envpat='(env::var(_os)?|env!|option_env!)[[:space:]]*\([[:space:]]*"[A-Za-z0-9_]*(KEY|TOKEN|SECRET|PASSWORD)'
src=(); for d in crates plugins apps; do [ -d "$d" ] && src+=("$d"); done
if [ "${#src[@]}" -gt 0 ] && { grep -rnEi "$envpat" "${src[@]}" --include='*.rs' || true; } \
  | grep -v '^crates/lilith-kernel/src/config/'; then
  echo "secrets: keys enter through the GUI only"; fail=1
fi

# every shell script parses
while IFS= read -r s; do bash -n "$s" || { echo "syntax: $s"; fail=1; }; done \
  < <(find scripts -name '*.sh' -type f 2>/dev/null)

if [ -z "${1:-}" ] && [ -x "$here/tests/run.sh" ]; then
  "$here/tests/run.sh" >/dev/null || { echo "guard self-tests: FAILED (run scripts/tests/run.sh)"; fail=1; }
fi
if [ "$fail" = 0 ]; then echo "check: ok"; else echo "check: FAILED"; exit 1; fi
